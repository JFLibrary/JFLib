// schwimmplatz -- (Munster, water) the vehicles that swim stand at the river: on the paved place on the west bank, in the front row, their noses to
// the water, beside the ramps so that those stay free (game2_core/fluss.rs `uferplatz`).  The BMP-3, the BMP-2 and the VBL stay on the park and drive
// there

use game2_core::bauart::Art;
use game2_core::fluss::uferplatz;
use game2_core::spiel::Spiel;
use physics::Vec3;

/// what stands here and on which place of the row
const PLAETZE: [(&str, usize); 5] = [("fuchs", 3), ("btr_82a", 1), ("viking", 7), ("btr_4", 9), ("acv", 13)];

/// it stands here and nowhere else: not on the park
pub fn nur_dort(a: Art) -> bool {
    PLAETZE.iter().any(|p| p.0 == a.datei())
}

pub fn hinstellen(s: &mut Spiel, hat: impl Fn(Art) -> bool) {
    let Some(k) = s.karte.as_ref().map(|k| k.gelaende.clone()) else { return };
    for (name, platz) in PLAETZE {
        let Some(art) = Art::ALLE.into_iter().find(|a| a.datei() == name && hat(*a)) else { continue };
        let (o, gier) = uferplatz(platz);
        let o = (Vec3::new(o.x, k.hoehe(o.x, o.z) + 0.05, o.z), gier);
        s.panzer_dazu(art, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(0);
        }
    }
}
