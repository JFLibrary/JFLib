// t_land_fahren -- (the region) game2 --test landstrich: into the cars that stand in the land, and off (game2_core gefahren.rs).  Parts (--teil NAME;
// --art NAME: only that kind):
//
//   einsteigen     cars of every kind where the land put them: the key's hint beside them, in, nothing jumps, off, out, left there; from far away and
//                  back it stands where it was left and nowhere else
//   wagenstrasse   along the roads through a town and on to a village: a small car, a bus, a lorry and trailer, a tractor, a motorcycle, an excavator
//   wagenacker     over a field, dry and wet: how fast, how long the brakes take
//   wagensteil     every kind stands on a road that climbs and gets up it
//   wagenwasser    beside a river: out at the other door; into it: the motor dies, one gets out and swims
//   wagenschutt    along a street of a town that was shelled, over what lies on it

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::autos::{self, Nr, Wagenart};
use game2_core::flugplatz::Land;
use game2_core::munster::Gelaende;
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::math::{atan2, sqrt};
use physics::{CharacterState, Iso, Quat, Vec3};

use crate::t_gefahren::{alle, name, schnell};
use crate::t_land_boden::{fahren, feld, gier, lauf, route, spiel};
use crate::t_panzer::neigung;
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

fn fern(a: [f64; 2], b: [f64; 2]) -> f64 {
    sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]))
}

/// the ground, a roof or a deck under a place
fn boden(s: &Spiel, p: Vec3) -> Option<f64> {
    s.sim.world().ray_cast(p + Vec3::new(0.0, 1.6, 0.0), -Vec3::Y, 12.0, &physics::Filter::mask(game2_core::welt::EBENE_WELT)).map(|h| h.1.point.y)
}

pub fn hinstellen(s: &mut Spiel, g: &Gelaende, p: Vec3, ziel: Vec3) {
    s.figur = CharacterState::new(Vec3::new(p.x, p.y.max(g.hoehe(p.x, p.z)) + 0.03, p.z));
    s.kamera.distance = 2.2;
    s.kamera_setzen();
    (s.kamera.yaw, s.kamera.pitch) = s.blick_auf(ziel);
    s.gier = s.kamera.yaw;
    s.kamera_setzen();
}

/// (for the notes, with --spur) twice a second: how fast it goes, how fast its wheels turn, how steep, on what
fn spur(c: &mut Ctx, s: &Spiel, t: u32) {
    if !crate::flag("--spur") || !t.is_multiple_of(60) {
        return;
    }
    let Some((p, f)) = s.panzer().and_then(|p| Some((p, p.zivil.as_ref()?))) else { return };
    let l = p.lage(&s.sim);
    c.note(&format!("  {:.1} s bei {:.1} {:.1} {:.1}: {:.1} km/h, Räder {:.1}, {:.1} % hinauf, {:?}, Gang {}, Gas {:.1}, Luft unter ihm {:.2}; {}", t as f64 * DT, l.pos.x, l.pos.y, l.pos.z, 3.6 * schnell(s), 3.6 * p.fahrt, 100.0 * l.rot.rotate(game2_core::panzer::VORN).y, f.boden, f.gang, f.gas, l.pos.y - boden(s, l.pos).unwrap_or(l.pos.y), worin(s)));
}

/// (for the notes) what is about a place: metre by metre the height over the ground of the first solid thing from above and from a man's height
fn umher(c: &mut Ctx, s: &Spiel, o: Vec3) {
    if !crate::flag("--spur") {
        return;
    }
    // (the ground alone, half a metre by half a metre: how high it is there, how high the land says; cm)
    if let Some(land) = s.karte.as_ref().and_then(|k| k.gelaende.land) {
        for k in -6..=6 {
            let mut z = String::new();
            for i in -6..=6 {
                let (x, zz) = (o.x + 0.5 * i as f64, o.z + 0.5 * k as f64);
                let y = s.sim.world().ray_cast(Vec3::new(x, o.y + 1.2, zz), -Vec3::Y, 6.0, &physics::Filter::mask(game2_core::welt::EBENE_WELT)).map(|(_, t)| t.point.y - o.y);
                z += &format!(" {:4.0}/{:<4.0}", 100.0 * y.unwrap_or(9.99), 100.0 * (game2_core::land_boden::fest(land, x, zz) - o.y));
            }
            c.note(&z);
        }
    }
    for k in -5..=5 {
        let mut z = String::new();
        for i in -5..=5 {
            let (x, zz) = (o.x + i as f64, o.z + k as f64);
            let ab = |h: f64| s.sim.world().ray_cast(Vec3::new(x, o.y + h, zz), -Vec3::Y, h + 6.0, &physics::Filter::mask(u32::MAX)).map(|(b, t)| (t.point.y - o.y, s.sim.world().body(b).map_or(0, |b| b.layers)));
            z += &match (ab(30.0), ab(1.9)) { (Some(a), Some(b)) => format!(" {:4.1}/{:4.1}e{:<3}", a.0, b.0, b.1), (Some(a), None) => format!(" {:4.1}/  - e0  ", a.0), _ => String::from("    -       ") };
        }
        c.note(&z);
    }
}

/// what the player's vehicle stands in
pub fn worin(s: &Spiel) -> String {
    let Some(p) = s.panzer() else { return String::new() };
    let Some(b) = s.sim.world().body(p.koerper) else { return String::new() };
    let mut v = Vec::new();
    s.sim.world().overlap(&b.shape, &b.iso, &physics::Filter::mask(u32::MAX).excluding(p.koerper), &mut v);
    let l = p.lage(&s.sim);
    v.iter().filter_map(|k| s.sim.world().body(*k)).map(|q| {
        let o = l.inverse_transform_point(q.iso.pos);
        let was = match &q.shape { physics::Shape::Mesh(_) => "Netz", physics::Shape::Hull(_) => "Hülle", physics::Shape::Capsule { .. } => "Kapsel", physics::Shape::Box { .. } => "Kasten", physics::Shape::Sphere { .. } => "Kugel" };
        format!("{was} (Ebene {}) bei {:.1} {:.1} {:.1}", q.layers, o.x, o.y, o.z)
    }).chain(s.karte.iter().filter_map(|k| k.gelaende.land).flat_map(|land| land.0.orte.iter().filter(|o| (o.x as f64 - l.pos.x).abs() + (o.z as f64 - l.pos.z).abs() < 4000.0).flat_map(|o| o.bestand.dinge.iter().map(move |d| (d, Vec3::new((o.x + d.x) as f64, l.pos.y, (o.z + d.z) as f64))))).filter(|d| (d.1 - l.pos).length() < 5.0).map(|(d, p)| {
        let o = l.inverse_transform_point(p);
        format!("{:?} bei {:.1} {:.1}", d.art, o.x, o.z)
    })).collect::<Vec<_>>().join(", ")
}

/// so many of each kind, from all over the land
fn wo_sie_stehen(land: Land, a: Wagenart, n: usize) -> Vec<(Nr, [f64; 2])> {
    let mut v = Vec::new();
    for (i, o) in land.0.orte.iter().enumerate() {
        for (k, d) in o.bestand.dinge.iter().enumerate() {
            if autos::von_ding(o, d).is_some_and(|w| w.0 == a) {
                v.push(((i as u16, k as u32), [(o.x + d.x) as f64, (o.z + d.z) as f64]));
            }
        }
    }
    // (--ort X,Z: the one that stands there)
    if let Some((x, z)) = crate::arg("--ort").and_then(|a| { let (x, z) = a.split_once(',')?; Some((x.parse::<f64>().ok()?, z.parse::<f64>().ok()?)) }) {
        v.retain(|w| fern(w.1, [x, z]) < 3.0);
        return v;
    }
    let schritt = (v.len() / n).max(1);
    v.into_iter().step_by(schritt).take(n).collect()
}

pub fn einsteigen(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let mut s = spiel(g, &[])?;
    let anfang = (s.sim.joints().count(), s.dinge.len());
    let (mut ein, mut zu, mut schlimm, mut fuhr) = (0usize, 0usize, 0.0f64, 0usize);
    for a in alle() {
        let wer = name(a);
        let (mut je, mut sprung, mut dicht) = ((0, 0), 0.0f64, 0);
        let da = wo_sie_stehen(land, a, 5);
        c.check(!da.is_empty() || crate::arg("--ort").is_some(), || format!("{wer}: im Land steht keiner"));
        for (nr, ort) in da {
            hinstellen(&mut s, g, Vec3::new(ort[0] + 4.0, g.hoehe(ort[0], ort[1]) + 0.2, ort[1]), Vec3::new(ort[0], 0.0, ort[1]));
            lauf(&mut s, 12, &NICHTS);
            let lage = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).and_then(|b| b.wagen_nahe(Vec3::new(ort[0], 0.0, ort[1]), 3.0).into_iter().find(|w| w.0 == nr));
            let Some((_, art, farbe, lage)) = lage else {
                // (one that somebody ran into before is no longer among the land's)
                c.check(s.autos.wagen.contains_key(&nr), || format!("{wer} bei {ort:.0?}: steht nicht da"));
                continue;
            };
            c.check(art == a, || format!("{wer} bei {ort:.0?}: ist {}", name(art)));
            // ---- at its doors: beside them, else at the tail
            let h = a.mass().halb;
            let seiten = [Vec3::new(h[0] + 0.7, 0.0, 0.3 * h[2]), Vec3::new(-h[0] - 0.7, 0.0, 0.3 * h[2]), Vec3::new(0.0, 0.0, -h[2] - 0.7), Vec3::new(0.0, 0.0, h[2] + 0.7)];
            let mut sagt = None;
            for q in seiten {
                let p = lage.transform_point(q);
                let y = boden(&s, p).unwrap_or(p.y);
                hinstellen(&mut s, g, Vec3::new(p.x, y, p.z), lage.transform_point(Vec3::new(0.0, 0.5 * h[1], 0.3 * q.z)));
                lauf(&mut s, 18, &NICHTS);
                sagt = s.hinweis.as_ref().map(|h| h.text.clone());
                // (in a row of parked cars that place may be in the next one: he goes on round it)
                if s.gefahren.nah.contains(&nr) && sagt.as_deref() == Some(game2_core::gefahren::worte(a)[1]) {
                    break;
                }
            }
            c.check(s.gefahren.nah.contains(&nr), || format!("{wer} bei {ort:.0?}: neben ihm steht kein Hinweis"));
            je.0 += 1;
            if sagt.as_deref() == Some(game2_core::gefahren::worte(a)[1]) {
                je.1 += 1;
            } else {
                c.note(&format!("{wer} bei {ort:.0?}: Hinweis {sagt:?}"));
            }
            if !s.wagen_einsteigen(nr) {
                dicht += 1;
                continue;
            }
            ein += 1;
            let w = s.autos.wagen.get(&nr).ok_or("kein Wagen")?;
            c.check(w.farbe == farbe && w.art == a, || format!("{wer} bei {ort:.0?}: andere Farbe"));
            let eben = |s: &Spiel| s.panzer().map_or(Iso::IDENTITY, |p| p.lage(&s.sim));
            let an = worin(&s);
            s.tick(&NICHTS);
            let mut d = (eben(&s).pos - lage.pos).length();
            lauf(&mut s, 119, &NICHTS);
            let e = eben(&s);
            d = d.max((e.pos - lage.pos).length());
            if d > 0.12 {
                c.note(&format!("{wer} bei {:.1} {:.1} {:.1}: {d:.2} m nach dem Einsteigen ({:.2} hoch), Boden {:?}; {an}", lage.pos.x, lage.pos.y, lage.pos.z, e.pos.y - lage.pos.y, boden(&s, lage.pos)));
                c.note(&format!("  danach {:.0} Grad, in: {}", neigung(&e), worin(&s)));
                umher(c, &s, lage.pos);
            }
            sprung = sprung.max(d);
            // ---- off: ahead, or back out of its place
            let mut weit = [0.0f64; 2];
            for (n, vor) in [1.0, -1.0].into_iter().enumerate() {
                let von = eben(&s).pos;
                for t in 0..200 {
                    s.tick(&Eingabe { vor, ..NICHTS });
                    if t % 20 == 0 {
                        spur(c, &s, 3 * t);
                    }
                }
                weit[n] = (eben(&s).pos - von).length();
                while schnell(&s) > 0.4 && s.modus == Modus::ImPanzer {
                    s.tick(&Eingabe { bremse: true, ..NICHTS });
                }
                if weit[n] > 4.0 {
                    break;
                }
            }
            let l = eben(&s);
            fuhr += usize::from(weit[0].max(weit[1]) > 1.0);
            let ueber = boden(&s, l.pos).map(|y| l.pos.y - y);
            if ueber.is_some_and(|u| u.abs() >= 0.9) {
                c.note(&format!("{wer} fuhr von {:.1?} nach {:.1?}, {:.0} Grad geneigt, {:.1} m/s; {}", lage.pos.to_array(), l.pos.to_array(), neigung(&l), schnell(&s), worin(&s)));
                umher(c, &s, l.pos);
            }
            c.check(ueber.is_none_or(|u| u.abs() < 0.9), || format!("{wer} bei {ort:.0?}: {ueber:?} m neben dem Boden"));
            c.check(neigung(&l) < 30.0, || format!("{wer} bei {ort:.0?}: liegt mit {:.0} Grad", neigung(&l)));
            // ---- out, left there
            s.tick(&Eingabe { benutzen: true, ..NICHTS });
            c.check(s.modus == Modus::ZuFuss, || format!("{wer} bei {ort:.0?}: kommt nicht heraus: {:?}", s.meldung.as_ref().map(|m| &m.text)));
            if s.modus != Modus::ZuFuss {
                let l = eben(&s);
                c.note(&format!("er steht bei {:.2?} (von {:.2?}), {:.0} Grad geneigt, Boden {:?}; {}", l.pos, lage.pos, neigung(&l), boden(&s, l.pos), worin(&s)));
                umher(c, &s, l.pos);
                s.wagen_aussteigen(true);
            }
            let f = s.figur.position;
            c.check((f.y - boden(&s, f).unwrap_or(f.y)).abs() < 0.6, || format!("{wer} bei {ort:.0?}: man steht nach dem Aussteigen {:.2} m neben dem Boden", f.y - boden(&s, f).unwrap_or(f.y)));
            // (five seconds after it moved last: one that ran against a bench is pushed off it first)
            for t in 0..900 {
                if t >= 520 && s.autos.wagen.get(&nr).is_some_and(|w| w.gefahren.is_none()) {
                    break;
                }
                s.tick(&NICHTS);
                // (--spur: how it comes to rest)
                if crate::flag("--spur") && t % 40 == 0 && let Some((k, _)) = s.autos.wagen.get(&nr).and_then(|w| w.gefahren) && let Some(p) = s.gefecht.as_ref().and_then(|g| g.panzer.last()) {
                    let l = p.lage(&s.sim);
                    c.note(&format!("  {:.1} s allein bei {:.2} {:.3} {:.2}, {:.1} Grad, {:?}", t as f64 / 60.0, l.pos.x, l.pos.y, l.pos.z, neigung(&l), s.sim.velocity(k)));
                }
            }
            let Some(w) = s.autos.wagen.get(&nr) else { return Err(format!("{wer}: verschwunden")) };
            c.check(w.gefahren.is_none(), || format!("{wer} bei {ort:.0?}: wird kein abgestellter mehr: {:?}, {:.1} Grad", w.gefahren.and_then(|k| s.sim.velocity(k.0)), neigung(&w.lage)));
            let ab = w.lage;
            if je.0 == 1 {
                // (far away and back again)
                hinstellen(&mut s, g, Vec3::new(ort[0] + 1900.0, 0.0, ort[1] + 900.0), Vec3::ZERO);
                lauf(&mut s, 60, &NICHTS);
                hinstellen(&mut s, g, ab.transform_point(Vec3::new(h[0] + 1.0, 0.0, 0.0)), ab.pos);
                lauf(&mut s, 30, &NICHTS);
                let w = s.autos.wagen.get(&nr).ok_or("weg")?;
                c.check((w.lage.pos - ab.pos).length() < 0.05 && w.farbe == farbe, || format!("{wer} bei {ort:.0?}: steht nach dem Wiederkommen {:.2} m weiter", (w.lage.pos - ab.pos).length()));
                let alt = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).is_some_and(|b| b.wagen_nahe(lage.pos, 3.0).iter().any(|w| w.0 == nr));
                c.check(!alt, || format!("{wer} bei {ort:.0?}: steht auch noch am alten Platz"));
            }
        }
        zu += dicht;
        schlimm = schlimm.max(sprung);
        c.check(je.1 * 5 >= je.0 * 3, || format!("{wer}: der Hinweis steht nur bei {} von {}", je.1, je.0));
        c.note(&format!("{wer:<16} {} von {} mit Hinweis, {dicht} mit verstellten Türen, bewegt sich beim Einsteigen höchstens {:.0} mm", je.1, je.0, 1000.0 * sprung));
        c.check(sprung < 0.12, || format!("{wer}: springt beim Einsteigen um {sprung:.2} m"));
    }
    let ende = (s.sim.joints().count(), s.dinge.len());
    c.note(&format!("{ein} bestiegen, {fuhr} fuhren mehr als einen Meter, {zu} mit verstellten Türen; Gelenke und Dinge {anfang:?} -> {ende:?}"));
    c.check(ende.0 == anfang.0 && ende.1 <= anfang.1 + 6, || format!("es bleibt etwas übrig: {anfang:?} -> {ende:?}"));
    c.check(fuhr * 10 >= ein * 9, || format!("nur {fuhr} von {ein} kommen von der Stelle"));
    Ok(())
}

/// a car on the ground there, the player in it, its motor running
pub fn drin(s: &mut Spiel, g: &Gelaende, a: Wagenart, ort: [f64; 2], gier: f64) -> Result<Nr, String> {
    // (with the ground under all of it)
    let (d, h) = (Quat::from_axis_angle(Vec3::Y, gier + core::f64::consts::PI), a.mass().halb);
    let y = |x: f64, z: f64| { let q = d.rotate(Vec3::new(x, 0.0, z)); g.hoehe(ort[0] + q.x, ort[1] + q.z) };
    let nick = atan2(y(0.0, -0.6 * h[2]) - y(0.0, 0.6 * h[2]), 1.2 * h[2]);
    let lage = Iso::new(Vec3::new(ort[0], y(0.0, 0.0) + 0.02, ort[1]), d.mul(Quat::from_axis_angle(Vec3::X, nick)));
    hinstellen(s, g, lage.transform_point(Vec3::new(h[0] + 1.0, 0.0, 0.0)), lage.pos);
    lauf(s, 20, &NICHTS);
    let nr = s.autos.stellen(a, 0, lage);
    s.tick(&NICHTS);
    if !s.wagen_einsteigen(nr) {
        return Err(format!("{}: niemand steigt ein: {:?}", name(a), s.meldung.as_ref().map(|m| &m.text)));
    }
    lauf(s, 90, &NICHTS);
    Ok(nr)
}

pub fn strasse(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use landstrich::orte::OrtArt;
    let laenge = |w: &[[f64; 2]]| -> f64 { w.windows(2).map(|w| fern(w[0], w[1])).sum() };
    let st: Vec<[f64; 2]> = land.0.orte.iter().filter(|o| matches!(o.art, OrtArt::Stadt | OrtArt::Grossstadt)).map(|o| [o.x as f64, o.z as f64]).collect();
    let doerfer: Vec<[f64; 2]> = land.0.orte.iter().filter(|o| o.art == OrtArt::Dorf).map(|o| [o.x as f64, o.z as f64]).collect();
    // (out of a town and into a village some kilometres off)
    let weg = st.iter().flat_map(|a| doerfer.iter().map(move |b| (*a, *b))).filter(|(a, b)| (2500.0..5000.0).contains(&laenge(&[*a, *b]))).map(|(a, b)| route(land, &[a, b])).find(|w| (3000.0..7000.0).contains(&laenge(w))).ok_or("keine Strecke")?;
    c.note(&format!("{:.0} m von {:.0?} nach {:.0?}", laenge(&weg), weg[0], weg[weg.len() - 1]));
    use Wagenart::*;
    for (a, tempo) in [(Kleinwagen, 14.0), (Sportwagen, 15.0), (Stadtbus, 11.0), (Koffer, 11.0), (Sattelzug, 9.0), (Traktor, 11.0), (Motorrad, 14.0), (Radbagger, 8.0)] {
        if crate::arg("--art").is_some_and(|n| !a.mass().name.contains(&n)) {
            continue;
        }
        let mut s = spiel(g, &[])?;
        let nr = drin(&mut s, g, a, weg[0], gier(Vec3::new(weg[0][0], 0.0, weg[0][1]), weg[2]))?;
        let f = fahren(&mut s, g, land, Some(&weg), weg[weg.len() - 1], tempo);
        let w = s.autos.wagen.get(&nr).ok_or("weg")?;
        c.note(&format!("{:<16} {:.1} km in {:.0} s ({:.0} km/h), {:.0} s gestanden, höchstens {:.0} Grad schief, {} Dellen; Takt {:.0} µs im Mittel, {:.1} ms der längste von tausend", name(a), f.weg / 1000.0, f.zeit, 3.6 * f.weg / f.zeit.max(1.0), f.steht, f.kippt, w.delle.stoesse, f.takt, f.tausend as f64 / 1e3));
        // (this driver takes no room for a trailer: in the last village's lanes it may end in a ditch)
        c.check(f.da || a == Sattelzug && f.weg > 0.9 * laenge(&weg), || format!("{}: kommt nicht an: nach {:.1} km bei {:.0?}, stand zuerst bei {:.0?}", name(a), f.weg / 1000.0, f.ende, f.fest_bei));
        // (a motorcycle rears up where it is ridden against a wall)
        c.check(if a == Motorrad { f.unter < 1.8 && f.kippt < 60.0 } else if a == Sattelzug { f.unter < 1.8 && f.kippt < 35.0 } else { f.unter < 1.2 && f.kippt < 25.0 }, || format!("{}: {:.1} m neben dem Boden, {:.0} Grad schief", name(a), f.unter, f.kippt));
    }
    Ok(())
}

/// a town's middle after a bombardment, a way along its streets on which rubble lies that a car gets over: the damage, the way, the highest and the lowest of it
pub fn schuttweg(land: Land) -> Option<(game2_core::zerstoerung::Zerstoerung, Vec<[f64; 2]>, [f64; 2])> {
    let m = crate::t_truemmer::stadtmitte(land);
    let mut z = game2_core::zerstoerung::Zerstoerung::default();
    crate::t_truemmer::beschuss_stadt(&mut z, land, m, 170.0, 0.35);
    let mut wahl: Option<(Vec<[f64; 2]>, [f64; 2])> = None;
    let mut zahlen = [0usize; 4];
    // (what stands beside the street, a lamp, a tree: the way leads past it, or a lorry hangs on its trunk and climbs the heap beside it)
    let steht: Vec<([f64; 2], f64)> = land.0.orte.iter().filter(|o| fern([o.x as f64, o.z as f64], m) < 4000.0).flat_map(|o| {
        let p = |x: f32, z: f32| [(o.x + x) as f64, (o.z + z) as f64];
        o.bestand.dinge.iter().map(move |d| (p(d.x, d.z), 0.6)).chain(o.bestand.baeume.iter().map(move |b| (p(b.x, b.z), 0.4)))
    }).filter(|q| fern(q.0, m) < 230.0).collect();
    // (more ways where the first ones have little on them)
    for k in 0..168 {
        if k >= 72 && wahl.as_ref().is_some_and(|w| w.1[0] > 0.2) {
            break;
        }
        let (s, c) = physics::math::sincos(k as f64 * core::f64::consts::TAU / 24.0);
        let r = [150.0, 105.0, 60.0, 165.0, 130.0, 85.0, 45.0][k / 24];
        let w = route(land, &[[m[0] + r * c, m[1] + r * s], [m[0] - r * c, m[1] - r * s]]);
        // (every metre: how high it lies, for the wheels on both sides; the way ends where a car would not go on: a heap, a hole, a step)
        let mut stueck: Vec<([f64; 2], [f64; 2])> = Vec::new();
        for q in w.windows(2) {
            let l = fern(q[0], q[1]).max(0.01);
            let d = [(q[1][0] - q[0][0]) / l, (q[1][1] - q[0][1]) / l];
            for n in 0..l as usize {
                let p = [q[0][0] + d[0] * n as f64, q[0][1] + d[1] * n as f64];
                stueck.push((p, [-1.0, 1.0].map(|r| z.auflage.an(p[0] - d[1] * r, p[1] + d[0] * r))));
            }
        }
        zahlen[0] += usize::from(!stueck.is_empty());
        zahlen[1] += stueck.len();
        zahlen[2] += stueck.iter().filter(|p| p.1.iter().any(|h| *h > 0.1)).count();
        zahlen[3] += stueck.iter().filter(|p| p.1.iter().any(|h| *h < -0.1)).count();
        // (the driver looks a dozen metres ahead and cuts the corners: nothing stands there either)
        let abkuerzung = |n: usize, q: [f64; 2]| {
            let (a, b) = (stueck[n].0, stueck[(n + 13).min(stueck.len() - 1)].0);
            let d = [b[0] - a[0], b[1] - a[1]];
            let t = (((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-6)).clamp(0.0, 1.0);
            fern(q, [a[0] + t * d[0], a[1] + t * d[1]])
        };
        let geht = |n: usize| steht.iter().all(|q| fern(q.0, stueck[n].0) > 1.5 + q.1 && abkuerzung(n, q.0) > 1.5 + q.1) && (0..2).all(|r| (-0.35..0.9).contains(&stueck[n].1[r]) && (n == 0 || (stueck[n].1[r] - stueck[n - 1].1[r]).abs() < 0.45));
        let mut von = 0;
        for n in 0..=stueck.len() {
            if n < stueck.len() && geht(n) {
                continue;
            }
            let v = &stueck[von..n];
            von = n + 1;
            let mass = |f: fn(f64, f64) -> f64| v.iter().flat_map(|p| p.1).fold(0.0, f);
            let oben = mass(f64::max);
            // (its ends lie free: there it is set down, there it arrives)
            if v.len() < 45 || v[..9].iter().chain(&v[v.len() - 4..]).any(|p| p.1.iter().any(|h| h.abs() > 0.1)) || wahl.as_ref().is_some_and(|a| oben <= a.1[0]) {
                continue;
            }
            wahl = Some((v.iter().skip(4).step_by(5).map(|p| p.0).collect(), [oben, mass(f64::min)]));
        }
    }
    if crate::flag("--spur") {
        crate::out(&format!("  Schuttwege: {} Wege, {} m, {} m mit Schutt, {} m in Löchern; genommen: {:?}\n", zahlen[0], zahlen[1], zahlen[2], zahlen[3], wahl.as_ref().map(|w| (w.0.len(), w.1))));
    }
    wahl.map(|(w, h)| (z, w, h))
}

pub fn schutt(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let (z, weg, [oben, unten]) = schuttweg(land).ok_or("kein Weg über Schutt")?;
    c.note(&format!("{:.0} m durch die beschossene Stadt von {:.0?} nach {:.0?}: Schutt bis {oben:.2} m, Löcher bis {unten:.2} m", weg.windows(2).map(|w| fern(w[0], w[1])).sum::<f64>(), weg[0], weg[weg.len() - 1]));
    c.check(oben > 0.15, || format!("auf keinem Weg liegt Schutt, über den man fährt: {oben:.2} m"));
    use Wagenart::*;
    for (a, tempo) in [(Kompakt, 6.0), (Gelaendewagen, 7.0), (Koffer, 5.5), (Traktor, 6.0)] {
        if crate::arg("--art").is_some_and(|n| !a.mass().name.contains(&n)) {
            continue;
        }
        let mut s = spiel(g, &[])?;
        let k = s.karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
        k.zerstoerung = z.clone();
        k.nachholen(&mut s.sim);
        let nr = drin(&mut s, g, a, weg[0], gier(Vec3::new(weg[0][0], 0.0, weg[0][1]), weg[2]))?;
        let f = fahren(&mut s, g, land, Some(&weg), weg[weg.len() - 1], tempo);
        let w = s.autos.wagen.get(&nr).ok_or("weg")?;
        c.note(&format!("{:<16} {:.0} m in {:.0} s, {:.0} s gestanden (zuerst bei {:.1?}), höchstens {:.0} Grad schief, {:.1} m neben dem Boden, {} Dellen; Takt {:.0} µs im Mittel, {:.1} ms der längste von tausend", name(a), f.weg, f.zeit, f.steht, f.fest_bei, f.kippt, f.unter, w.delle.stoesse, f.takt, f.tausend as f64 / 1e3));
        c.check(f.da, || format!("{}: bleibt im Schutt stecken: nach {:.0} m bei {:.0?}, stand zuerst bei {:.0?}", name(a), f.weg, f.ende, f.fest_bei));
        c.check(f.unter < 1.2 && f.kippt < 30.0, || format!("{}: {:.1} m neben dem Boden, {:.0} Grad schief im Schutt", name(a), f.unter, f.kippt));
    }
    Ok(())
}

pub fn acker(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use game2_core::gefahren::{untergrund, Untergrund};
    // (an arable one, one with grass)
    for will in [Untergrund::Acker, Untergrund::Wiese] {
        let Some([x, z]) = (0..60).filter_map(|n| feld(g, land, 260.0, 24.0, 0.05, 2.5, n)).find(|p| (-4..=4).all(|k| untergrund(land, p[0], p[1] + 28.0 * k as f64) == will)) else {
            c.note(&format!("{will:?}: kein Feld"));
            continue;
        };
        c.note(&format!("{will:?} bei {x:.0}, {z:.0}: trocken und nass: Tempo nach 8 s, dann Bremsweg"));
        // (every third kind in the suite, all of them as a part by itself)
        for a in alle().into_iter().step_by(if crate::nur_teil().is_some() { 1 } else { 3 }) {
            let mut zeile = String::new();
            for nass in [0.0, 1.0] {
                let mut s = spiel(g, &[])?;
                drin(&mut s, g, a, [x, z + 120.0], 0.0)?;
                s.gefahren.nass = nass;
                let (mut schief, mut hoch) = (0.0f64, 0.0f64);
                for t in 0..(8.0 / DT) as u32 {
                    spur(c, &s, t);
                    if s.figur.position.z < z - 100.0 || s.panzer().is_some_and(|p| p.lage(&s.sim).pos.z < z - 60.0) {
                        break;
                    }
                    s.tick(&Eingabe { vor: 1.0, ..NICHTS });
                    let Some(p) = s.panzer() else { break };
                    let l = p.lage(&s.sim);
                    schief = schief.max(neigung(&l));
                    hoch = hoch.max(l.pos.y - boden(&s, l.pos).unwrap_or(l.pos.y));
                }
                let v = schnell(&s);
                let von = s.panzer().map_or(Vec3::ZERO, |p| p.lage(&s.sim).pos);
                let mut t = 0;
                while schnell(&s) > 0.3 && t < 1500 {
                    s.tick(&Eingabe { bremse: true, ..NICHTS });
                    t += 1;
                }
                let weg = s.panzer().map_or(0.0, |p| (p.lage(&s.sim).pos - von).length());
                zeile += &format!("  {:.0} km/h {weg:.0} m ({:.1} m/s², {schief:.0}°)", 3.6 * v, v * v / (2.0 * weg.max(0.1)));
                c.check(v > 1.0 && schief < 25.0 && hoch < 0.8 && t < 1500, || format!("{} auf {will:?}: {:.0} km/h, {schief:.0} Grad schief, {hoch:.1} m hoch", name(a), 3.6 * v));
            }
            c.note(&format!("{:<16}{zeile}", name(a)));
        }
    }
    Ok(())
}

pub fn steil(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use landstrich::wege::Art as A;
    // (a road that climbs an eighth over fifty metres, nearly straight, outside the towns and away from the bridges: no wall beside it, nobody's car, the road on the ground)
    let bruecken: Vec<[f64; 2]> = land.0.bruecken().iter().flat_map(|b| b.linie.iter().map(|q| [q.0 .0 as f64, q.0 .1 as f64])).collect();
    let draussen = |p: [f64; 2]| land.0.orte.iter().all(|o| fern(p, [o.x as f64, o.z as f64]) > o.radius as f64 + 40.0) && bruecken.iter().all(|q| fern(p, *q) > 90.0);
    let mut best: Option<([f64; 2], [f64; 2], f64)> = None;
    for k in land.0.wege.kanten.iter().filter(|k| k.strasse() && !matches!(k.art, A::Feldweg | A::Waldweg | A::Erde)) {
        for w in k.punkte.windows(6).step_by(3) {
            let (a, b) = ([w[0].0 as f64, w[0].1 as f64], [w[5].0 as f64, w[5].1 as f64]);
            let l = fern(a, b);
            if l < 45.0 {
                continue;
            }
            let st = (g.hoehe(b[0], b[1]) - g.hoehe(a[0], a[1])) / l;
            if best.is_some_and(|q| (st.abs() - 0.12).abs() >= (q.2.abs() - 0.12).abs()) {
                continue;
            }
            let gerade = w.iter().all(|p| ((p.0 as f64 - a[0]) * (b[1] - a[1]) - (p.1 as f64 - a[1]) * (b[0] - a[0])).abs() / l < 1.2);
            // (as steep all the way: of one that begins with a ramp of a quarter this would say something else)
            let hoch = |t: f64| game2_core::land_boden::fest(land, a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            let gleich = (0..10).all(|i| ((hoch(0.1 * (i + 1) as f64) - hoch(0.1 * i as f64)) / (0.1 * l) - st).abs() < 0.035);
            if gerade && gleich && draussen(a) && draussen(b) {
                best = Some(if st > 0.0 { (a, b, st) } else { (b, a, -st) });
            }
        }
    }
    let (a, b, st) = best.ok_or("keine Steigung")?;
    c.note(&format!("{:.1} % bei {a:.0?} nach {b:.0?}: rollt in 5 s (m), Tempo nach 6 s bergauf", 100.0 * st));
    c.check(st > 0.09, || format!("steiler als {:.0} % ist keine Straße", 100.0 * st));
    for q in alle() {
        let mut s = spiel(g, &[])?;
        let l = fern(a, b);
        let t = (q.mass().halb[2] + 1.0) / l;
        // (its doors against a wall: a little farther on)
        let mut da = Err(String::new());
        for mehr in [0.0, 0.2, 0.4] {
            let t = t + mehr;
            da = drin(&mut s, g, q, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], gier(Vec3::new(a[0], 0.0, a[1]), b));
            if da.is_ok() {
                break;
            }
        }
        if let Err(e) = da {
            c.note(&e);
            continue;
        }
        let wo = |s: &Spiel| s.panzer().map_or(Vec3::ZERO, |p| p.lage(&s.sim).pos);
        let (von, steht_in) = (wo(&s), worin(&s));
        lauf(&mut s, 600, &NICHTS);
        let rollt = (wo(&s) - von).length();
        let mut v = 0.0f64;
        for t in 0..(6.0 / DT) as u32 {
            spur(c, &s, t);
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
            v = v.max(schnell(&s));
        }
        c.note(&format!("{:<16} {rollt:.2}  {:.0} km/h", name(q), 3.6 * v));
        c.check(rollt < 0.15 && v > 1.4, || format!("{}: rollt {rollt:.2} m, bergauf {:.0} km/h; {steht_in}", name(q), 3.6 * v));
    }
    Ok(())
}

pub fn wasser(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    // (a river's bank: the water deep, the land beside it even)
    let l = land.0;
    let mut ort = None;
    for q in l.wasser.laeufe.iter().filter(|q| q.halb[0] > 9.0) {
        let (dx, dz) = ((q.b.0 - q.a.0) as f64, (q.b.1 - q.a.1) as f64);
        let e = sqrt(dx * dx + dz * dz);
        let m = [0.5 * (q.a.0 + q.b.0) as f64, 0.5 * (q.a.1 + q.b.1) as f64];
        if e < 6.0 || game2_core::land_boden::auf_karte(m[0], m[1]) || !game2_core::land_boden::im_land(m[0], m[1], 800.0) {
            continue;
        }
        let n = [-dz / e, dx / e];
        // (from the middle outwards: where it is dry)
        let Some(r) = (4..60).map(|k| 0.5 * k as f64).find(|r| g.wasser(m[0] + n[0] * r, m[1] + n[1] * r) <= 0.0) else { continue };
        let tief = g.wasser(m[0], m[1]);
        let y = |r: f64| g.hoehe(m[0] + n[0] * r, m[1] + n[1] * r);
        let (fx, fz) = ((m[0] + n[0] * (r + 6.0)) as f32, (m[1] + n[1] * (r + 6.0)) as f32);
        if tief > 2.2 && (y(r + 9.0) - y(r + 3.0)).abs() < 0.5 && y(r + 3.0) - y(r) < 1.4 && l.dach(fx, fz) == 0.0 && l.kronen(fx, fz) == 0.0 && l.netz.nah(fx, fz, 0.0) > 8.0
            && l.staemme([fx - 14.0, fz - 14.0, fx + 14.0, fz + 14.0]).is_empty() {
            ort = Some((m, n, r, [dx / e, dz / e]));
            break;
        }
    }
    let Some((m, n, r, d)) = ort else {
        c.note("kein Ufer");
        return Ok(());
    };
    let da = |r: f64| [m[0] + n[0] * r, m[1] + n[1] * r];
    c.note(&format!("Ufer bei {:.0?}, das Wasser {:.1} m tief", da(r), g.wasser(m[0], m[1])));
    for a in [Wagenart::Kompakt, Wagenart::Koffer, Wagenart::Traktor, Wagenart::Motorrad] {
        // ---- along the bank, the driver's door over the water
        let mut s = spiel(g, &[])?;
        let nah = da(r + a.mass().halb[0] + 0.15);
        for seite in [1.0, -1.0] {
            let nach = [nah[0] + d[0] * 10.0 * seite, nah[1] + d[1] * 10.0 * seite];
            if let Err(e) = drin(&mut s, g, a, nah, gier(Vec3::new(nah[0], 0.0, nah[1]), nach)) {
                c.note(&e);
                continue;
            }
            for _ in 0..90 {
                s.tick(&Eingabe { bremse: true, ..NICHTS });
            }
            s.tick(&Eingabe { benutzen: true, ..NICHTS });
            let f = s.figur.position;
            c.check(s.modus == Modus::ZuFuss && g.wasser(f.x, f.z) < 0.4, || format!("{}: am Ufer ausgestiegen, das Wasser dort {:.1} m tief", name(a), g.wasser(f.x, f.z)));
            if s.modus != Modus::ZuFuss {
                s.wagen_aussteigen(true);
            }
            lauf(&mut s, 500, &NICHTS);
        }
        // ---- straight in
        let mut s = spiel(g, &[])?;
        let von = da(r + 9.0);
        drin(&mut s, g, a, von, gier(Vec3::new(von[0], 0.0, von[1]), m))?;
        for _ in 0..(12.0 / DT) as u32 {
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        }
        let l = s.panzer().map_or(Iso::IDENTITY, |p| p.lage(&s.sim));
        let nass = s.panzer().is_some_and(|p| p.wasser.abgesoffen);
        let mut raus = false;
        for _ in 0..600 {
            s.tick(&Eingabe { benutzen: true, ..NICHTS });
            if s.modus == Modus::ZuFuss {
                raus = true;
                break;
            }
        }
        lauf(&mut s, 240, &NICHTS);
        let f = s.figur.position;
        c.note(&format!("{:<16} im Wasser bei {:.0} {:.1} {:.0} (abgesoffen: {nass}), draußen {raus} auf {:.1}, Wasser dort {:.1} m", name(a), l.pos.x, l.pos.y, l.pos.z, f.y, g.wasser(f.x, f.z)));
        c.check(raus && f.y > g.hoehe(f.x, f.z) - 0.5, || format!("{}: aus dem Wasser kommt niemand heraus", name(a)));
    }
    Ok(())
}
