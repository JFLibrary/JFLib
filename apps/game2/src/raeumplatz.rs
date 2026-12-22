// raeumplatz -- (Munster, military round 3) who waits at the start of the clearing lane (game2_core raeumbahn.rs): the two engineers' tanks, each
// before its lane, beside them a lorry that brings new lines.  Called last by munster_hinstellen (app.rs), so that all others keep their numbers

use game2_core::bauart::Art;
use game2_core::raeumbahn::{SPUREN, STAND_Z, VERSORGER};
use game2_core::spiel::Spiel;
use physics::Vec3;

/// it stands here and nowhere else: not on the park
pub fn nur_dort(a: Art) -> bool {
    a.datei() == "keiler"
}

pub fn hinstellen(s: &mut Spiel, hat: impl Fn(Art) -> bool) {
    let Some(k) = s.karte.as_ref().map(|k| k.gelaende.clone()) else { return };
    let [x, z, gier] = VERSORGER;
    for (name, x, z, gier) in [("keiler", SPUREN[0], STAND_Z, 0.0), ("m1150_abv", SPUREN[1], STAND_Z, 0.0), ("lkw_man_hx", x, z, gier)] {
        let Some(art) = Art::ALLE.into_iter().find(|a| a.datei() == name && hat(*a)) else { continue };
        let o = (Vec3::new(x, k.hoehe(x, z) + 0.05, z), gier);
        s.panzer_dazu(art, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(0);
        }
    }
}
