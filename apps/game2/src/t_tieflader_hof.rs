// t_tieflader_hof -- (Munster) game2 --test tieflader, its last part: the heavy transporter where the training area puts it, among everything that stands
// there (schwertransport.rs): coupled from the first moment and after the reset, at rest, room about it and for its ramps, the way out free

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart};
use game2_core::spiel::{Eingabe, Spiel};
use physics::Vec3;

use crate::t_panzer::lauf;
use crate::t_tieflader::{g, gas, lage, mit, p, ruhe, tempo};
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    if let Err(e) = hof(c) {
        c.check(false, || e);
    }
}

fn hof(c: &mut Ctx) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(&crate::app::munster_gelaende())?;
    let der = |s: &Spiel, a: Art| g(s).panzer.iter().position(|p| p.bau.art == a).ok_or_else(|| format!("{} steht nicht auf dem Platz", a.name()));
    let (zug, tief) = (der(&s, Art::SltMammut)?, der(&s, Art::SltTieflader)?);
    let haengt = |s: &Spiel| g(s).auflieger(zug) == Some(tief);
    c.check(haengt(&s), || String::from("der SLT auf dem Hof ist vor dem ersten Takt nicht aufgesattelt"));
    let o = [zug, tief].map(|k| lage(&s, k).pos);
    lauf(&mut s, 60 * 20, &ruhe());
    let weg = |s: &Spiel| [zug, tief].iter().zip(o).map(|(&k, o)| (lage(s, k).pos - o).length()).fold(0.0, f64::max);
    c.check(haengt(&s) && weg(&s) < 0.15 && tempo(&s, zug) < 0.02, || format!("nach 20 s auf dem Hof: aufgesattelt {}, {:.2} m weiter", haengt(&s), weg(&s)));
    // ---- room about it: nobody nearer than three metres (their boxes as circles along their length)
    let kreise = |k: usize| -> Vec<(Vec3, f64)> {
        let (l, b) = (lage(&s, k), &p(&s, k).bau);
        let n = (b.halb.z / b.halb.x.max(0.5)).max(1.0) as i32;
        (-n..=n).map(|i| (l.transform_point(Vec3::new(0.0, 0.0, b.mitte.z + b.halb.z * f64::from(i) / f64::from(n))), b.halb.x)).collect()
    };
    let unser: Vec<_> = kreise(zug).into_iter().chain(kreise(tief)).collect();
    let nah = (0..g(&s).panzer.len()).filter(|&k| k != zug && k != tief).map(|k| (k, kreise(k).iter().flat_map(|a| unser.iter().map(move |b| Vec3::new(a.0.x - b.0.x, 0.0, a.0.z - b.0.z).length() - a.1 - b.1)).fold(f64::INFINITY, f64::min))).min_by(|a, b| a.1.total_cmp(&b.1)).ok_or("niemand sonst")?;
    c.check(nah.1 > 3.0, || format!("{} steht {:.1} m neben dem SLT", p(&s, nah.0).bau.art.name(), nah.1));
    c.note(&format!("auf dem Hof unter {} Fahrzeugen: der Nächste ist {} in {:.0} m", g(&s).panzer.len(), p(&s, nah.0).bau.art.name(), nah.1));
    // ---- its ramps come down where it stands, behind them is room for what is to drive up
    s.benutzen(&format!("panzer:{zug}"));
    lauf(&mut s, 20, &ruhe());
    s.tick(&Eingabe { auf: true, ..ruhe() });
    lauf(&mut s, 60 * 9, &ruhe());
    c.check(p(&s, tief).rampen_liegen(), || format!("die Rampen gehen auf dem Hof nicht herunter: {:?}", s.meldung.as_ref().map(|m| &m.text)));
    let l = lage(&s, tief);
    let frei = (0..g(&s).panzer.len()).filter(|&k| k != zug && k != tief).all(|k| { let a = l.inverse_transform_point(lage(&s, k).pos); a.x.abs() > 4.5 || a.z < 9.0 || a.z > 26.0 });
    c.check(frei, || String::from("hinter den Rampen steht jemand"));
    s.tick(&Eingabe { auf: true, ..ruhe() });
    lauf(&mut s, 60 * 9, &ruhe());
    // ---- away ahead, forty metres without touching anything
    let v = lage(&s, zug).pos;
    lauf(&mut s, 60 * 12, &gas(1.0));
    let w = lage(&s, zug).pos - v;
    c.check(haengt(&s) && w.x > 40.0 && w.z.abs() < 3.0, || format!("geradeaus vom Hof: {w:?}, aufgesattelt {}", haengt(&s)));
    // ---- everything back in its place: coupled at once
    mit(&mut s, |g, _| g.mein = zug);
    s.panzer_zuruecksetzen();
    c.check(haengt(&s) && weg(&s) < 0.1, || format!("gleich nach dem Aufstellen: aufgesattelt {}, {:.2} m daneben", haengt(&s), weg(&s)));
    lauf(&mut s, 60 * 5, &ruhe());
    c.check(haengt(&s) && weg(&s) < 0.15, || format!("5 s nach dem Aufstellen: aufgesattelt {}, {:.2} m daneben", haengt(&s), weg(&s)));
    // ---- nobody stands in a hatch that is not there
    let b = Bauart::lesen(Art::SltMammut)?;
    c.check(!crate::bild_panzer::hat_ausguck(&b) && crate::bild_panzer::hat_ausguck(&Bauart::lesen(Art::Leopard)?), || String::from("im Dach der Zugmaschine steht jemand"));
    Ok(())
}
