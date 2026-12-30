//! Bodies for what stands in works, yards, baths and on car parks (landstrich siedlung/technik.rs has their measures, game2 bild_land/haeuser/technik their
//! picture): a few boxes and rounds each.  A basin is full to its rim: nobody falls into it.

use alloc::vec::Vec;
use landstrich::siedlung::technik as t;
use landstrich::typen::Dingart;
use physics::math::sincos;
use physics::{Iso, Quat, Shape, Vec3};

/// half as broad, as high, as long as all of it (m; None: it is none of these or has no body)
pub fn halb(a: Dingart, wurf: u16) -> Option<[f64; 3]> {
    let v = wurf as usize;
    use Dingart as D;
    let hoch = match a {
        D::Rundbecken | D::Belebung | D::Absetzbecken | D::Sandfang => t::KRONE,
        D::Faulturm => if v == 0 { 13.0 } else { 22.0 },
        D::Gasblase => 8.0,
        D::Umspanner => 5.4,
        D::Schaltfeld => 4.2,
        D::Schwimmbecken | D::Planschbecken | D::Loeschteich => t::BECKENRAND,
        D::Sprungturm => 5.0,
        D::Wasserrutsche => 4.4,
        D::Haufen => 0.8 * t::HAUFEN[(v / 7).min(1)] * 0.66,
        D::Schuettbox => 2.4,
        D::Schrotthaufen => 2.6,
        D::Gitterboxen => 1.9,
        D::Reifenstapel => 1.2,
        D::Wrackstapel => 2.9,
        D::Stahllager => if v == 0 { 2.8 } else { 1.7 },
        D::Betonteile => if v == 0 { 1.5 } else { 0.8 },
        D::Ballen => if v < 2 { 0.9 } else { 1.7 },
        D::Kleintank => if v == 0 { 2.8 } else { 8.6 },
        D::Buerocontainer => if v == 1 { 5.4 } else { 2.7 },
        D::Foerderband => 5.0,
        D::Siebanlage => 7.0,
        D::Lichtmast => if v == 0 { 18.0 } else { 10.0 },
        D::Containerstapel => match v { 1 => 7.8, 5 | 8 => 2.6, _ => 5.2 },
        D::Zapfinsel => 1.6,
        D::Trainerbank => 2.1,
        D::Bandbruecke => 18.0,
        D::Kuehlaggregat => 2.4,
        D::Uebungsturm => 12.0,
        D::Wagenbox => 2.3,
        _ => return None,
    };
    let (x, z) = t::halb(a, wurf)?;
    Some([x as f64, 0.5 * hoch as f64, z as f64])
}

/// does it give way to a vehicle (else it is a wall)
pub fn gibt_nach(a: Dingart) -> bool {
    matches!(a, Dingart::Wagenbox | Dingart::Trainerbank | Dingart::Gitterboxen | Dingart::Reifenstapel | Dingart::Zapfinsel)
}

/// its shapes about where it stands: x across, y up, z the way it faces
pub fn formen(a: Dingart, wurf: u16, out: &mut dyn FnMut(Shape, Iso)) {
    use Dingart as D;
    let Some(h) = halb(a, wurf) else { return };
    let v = wurf as usize;
    let aus = core::cell::RefCell::new(out);
    let hinaus = |s: Shape, i: Iso| (aus.borrow_mut())(s, i);
    let quader = |x: [f64; 2], y: [f64; 2], z: [f64; 2]| hinaus(Shape::cuboid(Vec3::new(0.5 * (x[1] - x[0]), 0.5 * (y[1] - y[0]), 0.5 * (z[1] - z[0]))), Iso::new(Vec3::new(0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1]), 0.5 * (z[0] + z[1])), Quat::IDENTITY));
    let voll = 2.0 * h[1];
    match a {
        D::Schwimmbecken | D::Planschbecken | D::Loeschteich => {
            // (one steps over its rim into the water)
            for s in [-1.0f64, 1.0] {
                let q = |a: f64, b: f64| if s < 0.0 { [-b, -a] } else { [a, b] };
                quader(q(h[0] - 0.55, h[0]), [-2.2, voll], [-h[2], h[2]]);
                quader([-h[0] + 0.55, h[0] - 0.55], [-2.2, voll], q(h[2] - 0.55, h[2]));
            }
        }
        D::Schuettbox => {
            for s in [-1.0f64, 1.0] {
                quader([s * h[0] - if s > 0.0 { 0.4 } else { 0.0 }, s * h[0] + if s > 0.0 { 0.0 } else { 0.4 }], [-0.2, voll], [-h[2], h[2]]);
            }
            quader([-h[0] + 0.4, h[0] - 0.4], [-0.2, voll], [-h[2], -h[2] + 0.8]);
            quader([-h[0] + 0.4, h[0] - 0.4], [-0.2, 1.5], [-h[2] + 0.8, -h[2] + 2.0]);
            quader([-h[0] + 0.4, h[0] - 0.4], [-0.2, 0.7], [-h[2] + 2.0, -h[2] + 3.4]);
        }
        D::Haufen | D::Schrotthaufen => {
            // (a little lower than one sees it: it gives way)
            let (x, z) = (0.80 * h[0], 0.92 * h[2]);
            let ring = |r: f64, y: f64| (0..10).map(move |i| { let w = i as f64 * core::f64::consts::TAU / 10.0; let (s, c) = sincos(w); Vec3::new(x * r * c, y, z * r * s) });
            let p: Vec<Vec3> = ring(1.0, -0.4).chain(ring(1.0, 0.03 * voll)).chain(ring(0.5, 0.55 * voll)).chain(ring(0.16, 0.92 * voll)).collect();
            if let Ok(s) = Shape::hull_from_points(&p) {
                hinaus(s, Iso::IDENTITY);
            }
        }
        D::Rundbecken | D::Gasblase | D::Faulturm => {
            let rund = |x: f64, r: f64, y: [f64; 2]| {
                let ring = |y: f64| (0..16).map(move |i| { let w = (i as f64 + 0.5) * core::f64::consts::TAU / 16.0; let (s, c) = sincos(w); Vec3::new(x + r * c, y, r * s) });
                if let Ok(s) = Shape::hull_from_points(&ring(y[0]).chain(ring(y[1])).collect::<Vec<Vec3>>()) {
                    hinaus(s, Iso::IDENTITY);
                }
            };
            match (a, v) {
                (D::Rundbecken, v) => rund(0.0, (t::RUND[v.min(4)] + t::WAND) as f64, [-1.6, voll]),
                (D::Gasblase, _) => rund(0.0, 5.9, [-1.4, 7.0]),
                (_, 0) => rund(0.0, 6.35, [-1.5, voll]),
                _ => {
                    for x in [-9.6f64, 9.6] {
                        rund(x, 5.6, [-1.5, 5.0]);
                        rund(x, 6.9, [5.0, 14.0]);
                        rund(x, 4.0, [14.0, 20.0]);
                    }
                    quader([-1.8, 1.8], [-1.0, 22.6], [-2.2, 2.2]);
                }
            }
        }
        D::Schaltfeld => {
            for x in [-1.0f64, 1.0] {
                // (the third is half a bay)
                for z in [-10.6f64, -5.0, 0.0, 6.5, 11.0].into_iter().take(if v == 2 { 3 } else { 5 }) {
                    quader([x * 3.2 - 0.2, x * 3.2 + 0.2], [-0.5, voll], [z - 0.2, z + 0.2]);
                }
            }
            quader([-0.5, 0.5], [-0.3, 1.8], [0.3, 1.0]);
        }
        D::Umspanner => {
            quader([-h[0], h[0]], [-0.8, 0.4], [-h[2], h[2]]);
            quader([-2.6, 2.6], [0.4, 4.2], [-1.7, 1.7]);
        }
        D::Sprungturm => {
            quader([-1.1, 1.1], [-0.3, 3.0], [-1.9, 0.0]);
            quader([-1.3, 1.3], [2.84, 5.0], [-1.1, 0.9]);
            quader([3.0, 3.8], [-0.3, 1.0], [-2.0, 0.8]);
        }
        D::Wasserrutsche => {
            // (its stairs, its pipe a turn and a half about its middle)
            quader([-2.7, -0.7], [0.0, voll], [-8.6, -7.0]);
            let ring = |y: f64| (0..12).map(move |i| { let (s, c) = sincos(i as f64 * core::f64::consts::TAU / 12.0); Vec3::new(-1.67 + 3.9 * c, y, -4.4 + 3.9 * s) });
            if let Ok(s) = Shape::hull_from_points(&ring(1.0).chain(ring(3.0)).collect::<Vec<Vec3>>()) {
                hinaus(s, Iso::IDENTITY);
            }
        }
        D::Siebanlage => {
            quader([-2.0, 2.0], [0.0, voll], [-3.4, 3.4]);
            quader([-0.8, 0.8], [0.0, 2.6], [3.4, 9.0]);
        }
        D::Foerderband => {
            let lang = t::BAND[v.min(1)] as f64;
            quader([-0.8, 0.8], [0.0, 1.3], [-0.5 * lang, -0.12 * lang]);
            quader([-0.9, 0.9], [0.0, 2.8], [-0.12 * lang, 0.16 * lang]);
        }
        D::Bandbruecke => {
            // (its gallery climbs from 2.6 to 15.6 m, on three trestles)
            let l = t::BANDBRUECKE as f64;
            for z in [-0.32f64, 0.0, 0.32] {
                quader([-2.0, 2.0], [-0.5, 9.1 + 13.0 * z], [z * l - 0.4, z * l + 0.4]);
            }
            let ecken: Vec<Vec3> = [(-0.5f64, 2.6f64), (0.5, 15.6)].iter().flat_map(|&(z, y)| [(-1.4f64, -0.3f64), (1.4, -0.3), (1.4, 2.4), (-1.4, 2.4)].map(|(x, d)| Vec3::new(x, y + d, z * l))).collect();
            if let Ok(s) = Shape::hull_from_points(&ecken) {
                hinaus(s, Iso::IDENTITY);
            }
        }
        D::Lichtmast => quader([-0.16, 0.16], [-0.3, voll], [-0.16, 0.16]),
        D::Stahllager if v > 0 => quader([-1.25, 2.1], [-0.2, voll], [-1.8, 1.8]),
        D::Betonteile if v == 0 => quader([-2.2, 2.2], [-0.2, voll], [-1.6, 2.55]),
        D::Reifenstapel if v == 0 => quader([-1.1, 1.1], [-0.2, voll], [-0.7, 0.7]),
        D::Buerocontainer => quader([-1.22, 1.22], [-0.2, voll], [-3.02, 3.02]),
        D::Kuehlaggregat => quader([-1.1, 1.1], [-0.2, voll], [-2.1, 2.1]),
        D::Uebungsturm => quader([-2.2, 2.2], [-0.5, voll], [-2.2, 2.2]),
        D::Stahllager if v == 0 => quader([-h[0] + 0.1, h[0] - 0.1], [-0.2, voll], [-h[2] + 0.1, h[2] - 0.1]),
        D::Belebung | D::Absetzbecken | D::Sandfang => {
            let s = match a { D::Belebung => [t::BELEBUNG_BREIT, t::BELEBUNG[v.min(2)]], D::Absetzbecken => [t::ABSETZ_BREIT, t::ABSETZ[v.min(2)]], _ => t::SANDFANG };
            let (x, z) = (0.5 * s[0] as f64, 0.5 * s[1] as f64);
            quader([-x, x], [-1.6, voll], [-z, z]);
        }
        _ => quader([-h[0] + 0.08, h[0] - 0.08], [-0.2, voll], [-h[2] + 0.08, h[2] - 0.08]),
    }
}
