// bergeplatz -- (Munster) where the recovery lorry Bison waits, on the vehicle park's south-eastern edge, and the two that have broken down and wait
// for it: a light one right behind it, a lorry of four axles beside the road to the park (game2_core/abschleppen.rs).  Called last of all by
// munster_hinstellen (app.rs), so that all others keep their numbers

use game2_core::bauart::Art;
use game2_core::spiel::Spiel;
use physics::Vec3;

use core::f64::consts::{FRAC_PI_2, PI};

/// the Bison's place (x, z, yaw): it looks to the west, the way to the barracks and the one to the heath before it, room behind it
pub const STAND: [f64; 3] = [150.0, 851.0, FRAC_PI_2];
/// who has broken down where: its front towards the one that comes for it
pub const PANNEN: [(Art, [f64; 3]); 2] = [(Art::Foxhound, [166.5, 851.0, FRAC_PI_2]), (Art::SltMammut, [7.6, 690.0, PI])];

/// it stands here and nowhere else: not on the park's rows
pub fn nur_dort(a: Art) -> bool {
    a == Art::Bison
}

pub fn hinstellen(s: &mut Spiel, hat: impl Fn(Art) -> bool) {
    let Some(k) = s.karte.as_ref().map(|k| k.gelaende.clone()).filter(|_| hat(Art::Bison)) else { return };
    for (n, (art, [x, z, gier])) in core::iter::once((Art::Bison, STAND)).chain(PANNEN).enumerate().filter(|x| hat(x.1 .0)) {
        let o = (Vec3::new(x, k.hoehe(x, z) + 0.05, z), gier);
        s.panzer_dazu(art, o, o);
        let Some(g) = s.gefecht.as_mut() else { return };
        g.partei(0);
        if let Some(p) = g.panzer.last_mut().filter(|_| n > 0) {
            p.liegenbleiben();
        }
    }
}
