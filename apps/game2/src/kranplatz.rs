// kranplatz -- (Munster, military round 3) the three cranes' places in the barracks area: on the yard behind the workshop, about them what one can try
// them on, lorries with their sides open, a light car, pallets, crates and drums (game2_core kran.rs, ladung.rs).  Called last of all by
// munster_hinstellen (app.rs), so that all others keep their numbers

use game2_core::bauart::Art;
use game2_core::ladung::{sorte_nr, SORTEN};
use game2_core::spiel::Spiel;
use physics::Vec3;

/// from the west to the east: (they look to the north) the heavy crane, the car on its left, the lorry on its right; the middle one and the light one, a lorry between them
/// (x, z, yaw).  In front of the workshop's lanes the yard stays free
pub const WAGEN: [(Art, [f64; 3]); 6] = [
    (Art::Kranwagen, [-24.0, 956.0, 0.0]),
    (Art::ManSv, [-15.6, 955.0, 0.0]),
    (Art::Vbl, [-31.6, 947.8, 0.0]),
    (Art::KranMittel, [3.0, 959.4, 0.0]),
    (Art::FmtvM1083, [11.2, 959.6, 0.0]),
    (Art::KranLeicht, [19.6, 960.4, 0.0]),
];

/// what waits on each crane's left, the light one's on its right (x, z, from below)
const LASTEN: [(f64, f64, &[&str]); 13] = [
    (-31.4, 952.6, &["ladung_palette"]),
    (-31.4, 954.7, &["ladung_palette_kanister", "ladung_palette_kanister"]),
    (-31.4, 956.8, &["ladung_kiste_gross", "ladung_kiste_mittel"]),
    (-31.8, 958.8, &["ladung_fass"]),
    (-30.9, 958.8, &["ladung_fass"]),
    (-31.4, 961.6, &["ladung_luftpalette"]),
    (-31.4, 965.0, &["ladung_aggregat"]),
    (-4.6, 955.0, &["ladung_palette_kanister"]),
    (-4.6, 957.6, &["ladung_luftpalette"]),
    (-4.6, 961.4, &["ladung_kiste_gross", "ladung_kiste_mittel"]),
    (26.6, 957.0, &["ladung_palette"]),
    (26.6, 959.2, &["ladung_kiste_mittel", "ladung_kiste_mittel"]),
    (26.4, 961.2, &["ladung_fass"]),
];

/// how many loads that are
pub fn lasten() -> usize {
    LASTEN.iter().map(|l| l.2.len()).sum()
}

/// it stands here and nowhere else: not on the park
pub fn nur_dort(a: Art) -> bool {
    matches!(a, Art::Kranwagen | Art::KranMittel | Art::KranLeicht)
}

pub fn hinstellen(s: &mut Spiel, hat: impl Fn(Art) -> bool) {
    let Some(boden) = s.karte.as_ref().map(|k| k.gelaende.clone()).filter(|_| Art::ALLE.into_iter().any(|a| nur_dort(a) && hat(a))) else { return };
    // (the car is one that stays where it is while the others fight)
    for (art, [x, z, gier]) in WAGEN {
        if !hat(art) {
            continue;
        }
        let o = (Vec3::new(x, boden.hoehe(x, z) + 0.05, z), gier);
        s.panzer_dazu(art, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(0);
            if let Some(p) = g.panzer.last_mut().filter(|p| p.bau.ladeflaeche.is_some()) {
                p.offen = true;
            }
        }
    }
    let Some(g) = s.gefecht.as_mut() else { return };
    for (k, (x, z, was)) in LASTEN.into_iter().enumerate() {
        let mut y = boden.hoehe(x, z);
        for (n, name) in was.iter().enumerate() {
            let Some(sorte) = sorte_nr(name) else { continue };
            // (nobody puts them down quite straight)
            g.ladung.dazu(&mut s.sim, sorte, Vec3::new(x, y, z), core::f64::consts::FRAC_PI_2 + 0.02 * ((k * 3 + n * 2) % 5) as f64 - 0.04);
            y += 2.0 * SORTEN[sorte].halb.y + 0.002;
        }
    }
}
