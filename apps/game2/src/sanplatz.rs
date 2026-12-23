// sanplatz -- (Munster) where the ambulances and the two-axle lorry wait: on the street before the medical building of the barracks, at its southern
// edge one behind the other, the way out ahead of them to the east; behind each one there is room for its stretcher (game2_core/sanitaet.rs).
// Called last of all by munster_hinstellen (app.rs), so that all others keep their numbers

use game2_core::bauart::Art;
use game2_core::spiel::Spiel;
use physics::Vec3;

/// from the front to the back (x), how far south they stand (z), which way they look
pub const WAGEN: [(Art, f64); 4] = [(Art::SaniDreiachs, 67.0), (Art::SaniGelaende, 54.5), (Art::LkwSani, 43.0), (Art::LkwZwei, 31.0)];
pub const STREIFEN: f64 = 1058.45;
pub const GIER: f64 = -core::f64::consts::FRAC_PI_2;

/// it stands here and nowhere else: not on the park
pub fn nur_dort(a: Art) -> bool {
    a.sanitaet() || a == Art::LkwZwei
}

pub fn hinstellen(s: &mut Spiel, hat: impl Fn(Art) -> bool) {
    let Some(boden) = s.karte.as_ref().map(|k| k.gelaende.clone()) else { return };
    for (art, x) in WAGEN.into_iter().filter(|w| hat(w.0)) {
        let o = (Vec3::new(x, boden.hoehe(x, STREIFEN) + 0.05, STREIFEN), GIER);
        s.panzer_dazu(art, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(0);
        }
    }
}

/// (the window script: `cmd 36 N`) where the player stands on foot beside the N-th of them (its driver's door; 10 more: a good metre behind it), what
/// he looks at
pub fn stellen(s: &Spiel, n: usize) -> Option<(Vec3, Vec3)> {
    let g = s.gefecht.as_ref()?;
    let art = WAGEN.get(n % 10)?.0;
    let p = g.panzer.iter().find(|p| p.bau.art == art)?;
    let (l, m, h) = (p.lage(&s.sim), p.bau.mitte, p.bau.halb);
    let (o, z) = if n < 10 { (Vec3::new(h.x + 1.3, 0.0, p.bau.sehschlitz.z), p.bau.sehschlitz) } else { (Vec3::new(-0.2, 0.0, m.z - h.z - 1.1), Vec3::new(0.0, 1.6, m.z - h.z)) };
    Some((l.transform_point(o), l.transform_point(z)))
}
