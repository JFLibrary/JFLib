// bild_land/felder -- the open land's crops: what each looks like from above (the land's map paints the fields: ../karte), near by their plants
//
//   halme     the picture of what stands there
//   pflanzen  the crops as plants for render3d
//   beete     the fields about the eye as beds the GPU sows

pub mod beete;
pub mod halme;
pub mod pflanzen;

use landstrich::typen::Frucht;

/// a crop from above (sRGB): the ground between the rows, the plants, how many rows a texture has, how much of a row is plant, how patchy
pub fn aussehen(n: usize) -> ([f64; 3], [f64; 3], f64, f64, f64) {
    const ERDE: [f64; 3] = [0.50, 0.42, 0.33];
    match n {
        n if n == Frucht::Weizen as usize => ([0.60, 0.505, 0.30], [0.755, 0.645, 0.385], 60.0, 0.72, 0.10),
        n if n == Frucht::Gerste as usize => ([0.58, 0.52, 0.34], [0.72, 0.66, 0.46], 60.0, 0.75, 0.10),
        n if n == Frucht::Roggen as usize => ([0.56, 0.50, 0.33], [0.69, 0.62, 0.44], 60.0, 0.72, 0.12),
        n if n == Frucht::Hafer as usize => ([0.58, 0.54, 0.38], [0.70, 0.66, 0.48], 60.0, 0.70, 0.12),
        n if n == Frucht::Mais as usize => ([0.26, 0.31, 0.17], [0.37, 0.46, 0.24], 32.0, 0.66, 0.10),
        n if n == Frucht::Raps as usize => ([0.50, 0.50, 0.21], [0.755, 0.700, 0.235], 55.0, 0.85, 0.12),
        n if n == Frucht::Rueben as usize => ([0.36, 0.36, 0.24], [0.33, 0.46, 0.23], 48.0, 0.74, 0.12),
        n if n == Frucht::Kartoffeln as usize => ([0.46, 0.40, 0.31], [0.36, 0.46, 0.25], 32.0, 0.60, 0.14),
        n if n == Frucht::Sonnenblumen as usize => ([0.36, 0.40, 0.20], [0.58, 0.555, 0.20], 32.0, 0.66, 0.20),
        n if n == Frucht::Klee as usize => ([0.36, 0.46, 0.25], [0.42, 0.53, 0.30], 12.0, 0.90, 0.16),
        n if n == Frucht::Wiese as usize => ([0.44, 0.52, 0.31], [0.50, 0.57, 0.35], 8.0, 0.95, 0.20),
        n if n == Frucht::Weide as usize => ([0.42, 0.50, 0.30], [0.47, 0.54, 0.34], 6.0, 0.98, 0.30),
        n if n == Frucht::Heu as usize => ([0.55, 0.58, 0.38], [0.66, 0.63, 0.42], 4.0, 0.28, 0.12),
        n if n == Frucht::Stoppel as usize => ([0.62, 0.55, 0.40], [0.72, 0.65, 0.48], 72.0, 0.50, 0.10),
        n if n == Frucht::Acker as usize => ([0.45, 0.375, 0.29], ERDE, 48.0, 0.55, 0.14),
        n if n == Frucht::Brache as usize => ([0.50, 0.48, 0.34], [0.54, 0.54, 0.36], 5.0, 0.80, 0.40),
        n if n == Frucht::Wein as usize => ([0.50, 0.50, 0.34], [0.32, 0.42, 0.22], 12.0, 0.42, 0.10),
        n if n == Frucht::Hopfen as usize => ([0.46, 0.44, 0.30], [0.30, 0.41, 0.20], 8.0, 0.40, 0.10),
        n if n == Frucht::Obstwiese as usize => ([0.44, 0.52, 0.31], [0.34, 0.44, 0.23], 3.0, 0.40, 0.16),
        n if n == Frucht::Spargel as usize => ([0.60, 0.53, 0.41], [0.40, 0.46, 0.27], 14.0, 0.50, 0.08),
        n if n == Frucht::Kohl as usize => ([0.44, 0.40, 0.31], [0.40, 0.52, 0.38], 32.0, 0.70, 0.10),
        n if n == Frucht::Lavendel as usize => ([0.52, 0.48, 0.38], [0.50, 0.42, 0.58], 16.0, 0.56, 0.10),
        n if n == Frucht::Heide as usize => ([0.46, 0.44, 0.32], [0.52, 0.41, 0.45], 3.0, 0.60, 0.50),
        _ => ([0.38, 0.40, 0.27], [0.47, 0.46, 0.32], 3.0, 0.60, 0.50),
    }
}

/// a crop's mean colour from above (sRGB)
pub fn mittel(n: usize) -> [f64; 3] {
    let (unten, oben, _, dicht, _) = aussehen(n);
    core::array::from_fn(|k| unten[k] + (oben[k] - unten[k]) * dicht)
}
