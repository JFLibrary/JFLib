// containerplatz -- (Munster) the containers' yard: on the loading yard of the barracks (kaserne.rs), in front of the eastern shelter.  Two hook lorries,
// one of them loaded, the container lifter, and what they can be tried on: containers, two of them one on the other, flat racks with pallets and
// without (game2_core container.rs, hakenlader.rs, containerheber.rs).  Called last of all by munster_hinstellen (app.rs), so that all others keep
// their numbers.
//
// The yard is 80 m long and 30 m deep, all of it concrete: behind an empty lorry it needs 15 m, level.

use core::f64::consts::{FRAC_PI_2, PI};

use game2_core::bauart::Art;
use game2_core::container::{inhalt_nr, CONTAINER, LADEPRITSCHE};
use game2_core::ladung::sorte_nr;
use game2_core::spiel::Spiel;
use physics::Vec3;

/// where the player begins there (x, z), what he looks at (x, z): militaer.rs
pub const FUSS: [f64; 4] = [134.0, 950.5, 150.0, 956.0];

/// the yard's free ground [x0, z0, x1, z1]
pub const HOF: [f64; 4] = [120.0, 938.0, 200.0, 968.0];

/// (x, z, yaw as a vehicle's: 0 looks to the north) the empty lorry looks to the west, a container just behind its tail; the loaded one beside
/// the row; the lifter looks to the east at a container that lies across before it
pub const WAGEN: [(Art, [f64; 3]); 3] = [
    (Art::ContainerLkw, [129.0, 944.5, FRAC_PI_2]),
    (Art::ContainerLkw, [170.0, 943.5, FRAC_PI_2]),
    (Art::Containerheber, [180.0, 955.0, -FRAC_PI_2]),
];

/// what stands there: its kind, what is in it, its place (x, z, yaw: where its hook bar points), what is on it, tied down or not
type Platz = (usize, &'static str, [f64; 3], &'static [Last], bool);
/// a load on a rack: its kind, where on it (x, z), from below
type Last = (&'static str, f64, f64);

const MUNITION: &[Last] = &[("ladung_kiste_gross", -0.60, 2.10), ("ladung_kiste_gross", 0.62, 2.10), ("ladung_palette", -0.60, 0.70), ("ladung_palette", 0.62, 0.72), ("ladung_luftpalette", 0.0, -1.35)];
const FAESSER: &[Last] = &[("ladung_luftpalette_fass", 0.0, 1.60), ("ladung_palette_kanister", -0.60, -0.50), ("ladung_palette_kanister", 0.60, -0.48), ("ladung_aggregat", 0.0, -2.00)];
const AUF_DEM_WAGEN: &[Last] = &[("ladung_luftpalette", 0.0, 1.55), ("ladung_luftpalette", 0.0, -1.20)];

pub const PLAETZE: [Platz; 8] = [
    // behind the empty lorry
    (CONTAINER, "leer", [138.3, 944.5, -FRAC_PI_2], &[], true),
    // the row beside street B, the bars to the yard
    (CONTAINER, "Kisten", [142.5, 961.0, PI], &[], true),
    (CONTAINER, "Kisten", [147.5, 961.0, PI], &[], true),
    (CONTAINER, "leer", [147.5, 961.0, PI], &[], true),
    (LADEPRITSCHE, "leer", [157.5, 961.0, PI], MUNITION, true),
    (LADEPRITSCHE, "leer", [162.5, 961.0, PI], FAESSER, false),
    (LADEPRITSCHE, "leer", [167.5, 961.0, PI], &[], true),
    // across before the lifter
    (CONTAINER, "Kisten", [194.0, 955.0, PI], &[], true),
];

/// how many loads that are
pub fn lasten() -> usize {
    PLAETZE.iter().map(|p| p.3.len()).sum::<usize>() + AUF_DEM_WAGEN.len()
}

/// they stand here and nowhere else: not on the park
pub fn nur_dort(a: Art) -> bool {
    matches!(a, Art::ContainerLkw | Art::Containerheber)
}

pub fn hinstellen(s: &mut Spiel, hat: impl Fn(Art) -> bool) {
    let Some(boden) = s.karte.as_ref().map(|k| k.gelaende.clone()).filter(|_| Art::ALLE.into_iter().any(|a| nur_dort(a) && hat(a))) else { return };
    let mut beladen = None;
    for (n, (art, [x, z, gier])) in WAGEN.into_iter().enumerate() {
        if !hat(art) {
            continue;
        }
        let o = (Vec3::new(x, boden.hoehe(x, z) + 0.05, z), gier);
        s.panzer_dazu(art, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(0);
            if n == 1 {
                beladen = Some(g.panzer.len() - 1);
            }
        }
    }
    let Some(g) = s.gefecht.as_mut() else { return };
    let auf = |g: &mut game2_core::gefecht::Gefecht, sim: &mut physics::Simulation, n: usize, was: &[Last]| {
        let (l, um) = (g.aufsaetze.alle[n].lage, game2_core::container::gier(g.aufsaetze.alle[n].lage.rot));
        for (k, &(name, x, z)) in was.iter().enumerate() {
            let Some(sorte) = sorte_nr(name) else { continue };
            // (nobody puts them down quite straight)
            g.ladung.dazu(sim, sorte, l.transform_point(Vec3::new(x, 0.301, z)), um + FRAC_PI_2 + 0.015 * (k % 3) as f64 - 0.015);
        }
    };
    let mut unten: Option<([f64; 2], f64)> = None;
    for (sorte, was, [x, z, gier], last, fest) in PLAETZE {
        // (one at the same place as the one before it stands on that)
        let y = match unten {
            Some((o, hoch)) if o == [x, z] => hoch,
            _ => boden.hoehe(x, z),
        };
        let n = g.aufsaetze.dazu(&mut s.sim, sorte, inhalt_nr(was).unwrap_or(0), Vec3::new(x, y, z), gier);
        let a = &mut g.aufsaetze.alle[n];
        (a.verzurrt, a.start_verzurrt) = (fest, fest);
        unten = Some(([x, z], a.lage.pos.y + a.art().hoch));
        auf(g, &mut s.sim, n, last);
    }
    if let Some(n) = beladen.and_then(|k| g.aufsatz_beladen(&mut s.sim, k, LADEPRITSCHE, 0)) {
        auf(g, &mut s.sim, n, AUF_DEM_WAGEN);
    }
}
