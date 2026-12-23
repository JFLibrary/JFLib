// schwertransport -- (Munster) where the SLT Mammut waits: along the southern edge of the vehicle park, behind both rows, tractor and low-loader
// coupled, the way out ahead of it to the east, room behind it for whatever is to drive up its ramps from the west (game2_core/tieflader.rs).
// Called last of all by munster_hinstellen (app.rs), so that all others keep their numbers

use game2_core::bauart::Art;
use game2_core::spiel::Spiel;
use game2_core::tieflader::hinter;
use physics::{Quat, Vec3};

/// the tractor's place (x, z, yaw); the train is 24 m long, its ramps five more
pub const STAND: [f64; 3] = [-32.0, 851.0, -core::f64::consts::FRAC_PI_2];

pub fn hinstellen(s: &mut Spiel, hat: impl Fn(Art) -> bool) {
    let Some(k) = s.karte.as_ref().map(|k| k.gelaende.clone()) else { return };
    let [x, z, gier] = STAND;
    let vorn = s.gefecht.as_ref().map_or(0, |g| g.panzer.len());
    let mut o = Vec3::new(x, k.hoehe(x, z) + 0.05, z);
    let mut da = [false; 2];
    for (n, art) in [Art::SltMammut, Art::SltTieflader].into_iter().enumerate().filter(|x| hat(x.1)) {
        if n == 1 && da[0] {
            // (its pin over the saddle)
            let Some(h) = s.gefecht.as_ref().and_then(|g| hinter(&g.bau[Art::SltMammut.nr()], &g.bau[art.nr()])) else { return };
            o += Quat::from_axis_angle(Vec3::Y, gier).rotate(Vec3::new(0.0, h.y.max(0.0), -h.z));
        }
        let platz = (o, gier + n as f64 * core::f64::consts::PI);
        s.panzer_dazu(art, platz, platz);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(0);
        }
        da[n] = true;
    }
    if let Some(g) = s.gefecht.as_mut().filter(|_| da == [true; 2]) {
        g.aufsatteln(&mut s.sim, vorn, vorn + 1);
    }
}
