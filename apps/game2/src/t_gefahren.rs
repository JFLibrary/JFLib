// t_gefahren -- (the region) game2 --test gefahren: into any parked car and off (game2_core gefahren.rs), on a plain without a window.  Parts (--teil NAME):
//
//   arten        every kind with a driver's seat: in where it stands (nothing jumps), off, up to its speed, a bend, a stop, out, left there
//   kippen       at every speed the steering held over to one side: no car falls over
//   aufprall     against a wall at 20 to 130 km/h: dents, the motor, the tyres, nobody bounces about
//   stufe        full throttle against a crate as high as a man's chest: no wheel gets it up there; a kerb it does get over
//   tueren       a wall on one side: out at the other; on both: the rear; all round: not at all
//   wechsel      two hundred changes: no body, no thing, no vehicle is left over
//   arbeit       what a key moves is what it says: a tipper's body, a tractor's linkage, an arm only where there is one; each such joint has a name and moves
//   gleich       the same twice gives the same, to the last bit
//   zerlegt      (with a world: --munster DIR) every kind's model comes apart as one drives it: wheels, steering wheel, hands of the gauges, lamps, doors

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::autos::{Nr, Wagenart};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::math::sqrt;
use physics::{Iso, Quat, Vec3};

use crate::t_panzer::{ebene, lauf, neigung, p, X};
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;
const KMH: f64 = 1.0 / 3.6;

pub fn run(c: &mut Ctx) {
    let teil = crate::nur_teil();
    for (n, f) in [("arten", arten as fn(&mut Ctx) -> Result<(), String>), ("kippen", kippen), ("aufprall", aufprall), ("stufe", stufe), ("tueren", tueren), ("wechsel", wechsel), ("gleich", gleich), ("ruhe", ruhe), ("arbeit", arbeit), ("zerlegt", zerlegt)] {
        if crate::t_land_boden::dabei(teil.as_deref(), n) {
            if let Err(e) = f(c) {
                c.check(false, || format!("{n}: {e}"));
            }
        }
    }
}

/// the kinds somebody can drive (--art NAME: only this one)
pub fn alle() -> Vec<Wagenart> {
    let nur = crate::arg("--art");
    Wagenart::ALLE.into_iter().filter(|a| a.texte().is_some() && nur.as_deref().is_none_or(|n| a.mass().name.contains(n))).collect()
}

pub fn name(a: Wagenart) -> &'static str {
    a.mass().name.trim_start_matches("zivil_").trim_start_matches("ziv_")
}

/// how fast it goes over the ground (m/s)
pub fn schnell(s: &Spiel) -> f64 {
    s.panzer().and_then(|p| s.sim.velocity(p.koerper)).map_or(0.0, |v| sqrt(v.0.x * v.0.x + v.0.z * v.0.z))
}

/// a car on the plain that faces -z, the player beside its door
pub fn steht(a: Wagenart, ort: Vec3, grad: f64) -> Result<(Spiel, Nr), String> {
    let mut s = ebene()?;
    let nr = s.autos.stellen(a, 3, Iso::new(ort, Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI + grad * crate::t_panzer::GRAD)));
    s.figur.position = ort + Vec3::new(a.mass().halb[0] + 1.2, 0.0, 0.0);
    lauf(&mut s, 3, &NICHTS);
    Ok((s, nr))
}

/// ... and the player in it, the motor running
pub fn drin(a: Wagenart) -> Result<(Spiel, Nr), String> {
    let (mut s, nr) = steht(a, Vec3::new(X, 0.0, 0.0), 0.0)?;
    if !s.wagen_einsteigen(nr) {
        return Err(format!("{}: nobody gets in", name(a)));
    }
    lauf(&mut s, 120, &NICHTS);
    Ok((s, nr))
}

/// it rolls at this speed from now on
pub fn schub(s: &mut Spiel, v: f64) {
    let Some((k, l)) = s.panzer().map(|p| (p.koerper, p.lage(&s.sim))) else { return };
    let d = l.rot.rotate(Vec3::Z);
    s.sim.set_velocity(k, d * v, Vec3::ZERO);
    if let Some(a) = s.panzer().and_then(|p| p.zivil.as_ref()).and_then(|f| f.auflieger.as_ref()).map(|a| a.koerper) {
        s.sim.set_velocity(a, d * v, Vec3::ZERO);
    }
    let Some(g) = s.gefecht.as_mut() else { return };
    let mein = g.mein;
    if let Some(q) = g.panzer.get_mut(mein) {
        q.fahrt = v;
        let voll = q.bau.w.vor;
        if let Some((f, z)) = q.zivil.as_mut().zip(q.bau.zivil.as_ref()) {
            f.gang = z.fahrart.gaenge.iter().position(|g| v < g * voll * 0.9).unwrap_or(z.fahrart.gaenge.len() - 1) as i8 + 1;
            f.tritt = 0.0;
        }
    }
}

fn arten(c: &mut Ctx) -> Result<(), String> {
    c.note("Art: Sprung beim Einsteigen (mm, Grad); 0-30, 0-50, 0-80 km/h (s); nach 25 s (km/h); Bremsweg aus 50 (oder dem, was sie läuft); Wendekreis (m); Wanken");
    for a in alle() {
        let wer = name(a);
        let (mut s, nr) = steht(a, Vec3::new(X, 0.0, 0.0), 0.0)?;
        let Some(vorher) = s.autos.wagen.get(&nr).map(|w| w.lage) else { return Err(String::from("no car")) };
        // (one that was only put down has no body until something comes near)
        let koerper = s.sim.len() + usize::from(s.autos.wagen.get(&nr).is_some_and(|w| w.koerper().is_none()));
        // ---- in
        c.check(s.wagen_einsteigen(nr) && s.modus == Modus::ImPanzer, || format!("{wer}: nobody gets in"));
        if s.modus != Modus::ImPanzer {
            continue;
        }
        let mut sprung: (f64, f64) = (0.0, 0.0);
        for _ in 0..240 {
            s.tick(&NICHTS);
            let l = p(&s).lage(&s.sim);
            sprung.0 = sprung.0.max((l.pos - vorher.pos).length());
            let (u, w) = (l.rot.rotate(Vec3::Y), vorher.rot.rotate(Vec3::Y));
            sprung.1 = sprung.1.max((u - w).length() / crate::t_panzer::GRAD);
        }
        c.check(sprung.0 < 0.020 && sprung.1 < 0.35, || format!("{wer}: it jumps by {:.0} mm, {:.2} degrees as somebody gets in", 1000.0 * sprung.0, sprung.1));
        // (he looks through windows, never through a tank's periscopes)
        let sicht = p(&s).fahrersicht();
        c.check(!sicht.im_stahl(), || format!("{wer}: its driver looks through {sicht:?}"));
        // ---- off
        let voll = p(&s).bau.w.vor;
        let mut zeiten = [0.0; 3];
        let mut v = 0.0;
        for t in 0..(25.0 / DT) as u32 {
            if p(&s).lage(&s.sim).pos.z < -600.0 {
                break;
            }
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
            v = schnell(&s);
            for (z, k) in zeiten.iter_mut().zip([30.0, 50.0, 80.0]) {
                if *z == 0.0 && v >= k * KMH {
                    *z = t as f64 * DT;
                }
            }
        }
        let gerade = p(&s).lage(&s.sim).pos.x - X;
        c.check(gerade.abs() < 1.5, || format!("{wer}: it wanders {gerade:.1} m off the straight"));
        c.check(v < 1.06 * voll && v > 0.42 * voll, || format!("{wer}: {:.0} km/h after 25 s, it can do {:.0}", v / KMH, voll / KMH));
        // ---- a stop
        let von = (50.0 * KMH).min(0.9 * voll);
        while schnell(&s) > von {
            s.tick(&Eingabe { vor: if schnell(&s) > von + 1.0 { -1.0 } else { 0.0 }, ..NICHTS });
        }
        let (o, v0) = (p(&s).lage(&s.sim).pos, schnell(&s));
        let mut n = 0;
        let mut nick: f64 = 0.0;
        while schnell(&s) > 0.1 && n < 1200 {
            s.tick(&Eingabe { vor: -1.0, ..NICHTS });
            nick = nick.max(neigung(&p(&s).lage(&s.sim)));
            n += 1;
        }
        let weg = (p(&s).lage(&s.sim).pos - o).length();
        let brems = v0 * v0 / (2.0 * weg.max(0.1));
        c.check(brems > 3.0 && brems < 9.5 && nick < 6.0, || format!("{wer}: it stops at {brems:.1} m/s², dips {nick:.1} degrees"));
        // ---- a full circle at a walking pace
        lauf(&mut s, 30, &NICHTS);
        let (mut box_, mut wank) = ([f64::MAX, f64::MIN, f64::MAX, f64::MIN], 0.0f64);
        let langsam = (0.4 * voll).min(3.2);
        let mut grad = 0.0;
        let mut alt = crate::t_panzer::gier(&s);
        for t in 0..9000 {
            s.tick(&Eingabe { vor: if schnell(&s) < langsam { 0.6 } else { 0.0 }, seite: 1.0, ..NICHTS });
            let g = crate::t_panzer::gier(&s);
            grad += game::camera::wrap_angle(g - alt).abs();
            alt = g;
            let q = p(&s).lage(&s.sim).pos;
            if t > 240 {
                box_ = [box_[0].min(q.x), box_[1].max(q.x), box_[2].min(q.z), box_[3].max(q.z)];
            }
            wank = wank.max(neigung(&p(&s).lage(&s.sim)));
            if grad > 7.6 {
                break;
            }
        }
        let kreis = (box_[1] - box_[0]).max(box_[3] - box_[2]);
        c.check(grad > 7.5 && kreis < 29.0, || format!("{wer}: it turned {:.0} degrees, its circle is {kreis:.1} m", grad / crate::t_panzer::GRAD));
        // ---- back
        for _ in 0..600 {
            s.tick(&Eingabe { vor: if schnell(&s) > 0.3 { 0.0 } else { 0.0 }, bremse: true, ..NICHTS });
        }
        let (o, r) = { let l = p(&s).lage(&s.sim); (l.pos, l.rot.rotate(Vec3::Z)) };
        for _ in 0..360 {
            s.tick(&Eingabe { vor: -1.0, ..NICHTS });
        }
        let zurueck = (p(&s).lage(&s.sim).pos - o).dot(r);
        c.check(zurueck < -1.0, || format!("{wer}: back it went {zurueck:.1} m"));
        while schnell(&s) > 0.2 {
            s.tick(&Eingabe { bremse: true, ..NICHTS });
        }
        lauf(&mut s, 60, &NICHTS);
        // ---- out; it stays where he left it, a parked one again after a while
        let ort = p(&s).lage(&s.sim);
        s.tick(&Eingabe { benutzen: true, ..NICHTS });
        c.check(s.modus == Modus::ZuFuss, || format!("{wer}: he does not get out"));
        let neben = s.figur.position;
        for t in 0..800 {
            s.tick(&NICHTS);
            if crate::flag("--spur") && t % 20 == 0 {
                if let Some(w) = s.autos.wagen.get(&nr) {
                    c.note(&format!("{t}: {:.4?}, gefahren {:?}, {:?}", w.lage.pos - ort.pos, w.gefahren, w.koerper().and_then(|k| s.sim.velocity(k))));
                }
            }
        }
        let da = s.autos.wagen.get(&nr).map(|w| (w.lage, w.gefahren.is_some(), w.haltung.is_some()));
        c.check(da.as_ref().is_some_and(|d| !d.1 && d.2 && (d.0.pos - ort.pos).length() < 0.05), || format!("{wer}: left at {:?}, now {:?}", ort.pos, da));
        c.check(s.gefecht.as_ref().is_some_and(|g| g.panzer.is_empty()), || format!("{wer}: still a vehicle"));
        c.check(s.sim.len() == koerper, || format!("{wer}: {} bodies, before {koerper}", s.sim.len()));
        c.check((neben - ort.pos).length() < a.mass().halb[2] + 2.5, || format!("{wer}: he stands {:.1} m off", (neben - ort.pos).length()));
        c.note(&format!("{wer:<16} {:>2.0} mm {:.2}°  {:>4.1} {:>4.1} {:>4.1} s  {:>3.0} km/h  {weg:>4.1} m aus {:.0} ({brems:.1} m/s², nickt {nick:.1}°)  {kreis:>4.1} m  wankt {wank:.1}°", 1000.0 * sprung.0, sprung.1, zeiten[0], zeiten[1], zeiten[2], v / KMH, v0 / KMH));
    }
    Ok(())
}

fn kippen(c: &mut Ctx) -> Result<(), String> {
    c.note("Art: am stärksten geneigt (Grad) bei voll eingeschlagener Lenkung aus 30, 50, 80, 120, 160 km/h; querab (m/s²)");
    for a in alle() {
        let wer = name(a);
        let mut zeile = String::new();
        for kmh in [30.0, 50.0, 80.0, 120.0, 160.0] {
            let (mut s, _) = drin(a)?;
            if kmh * KMH > p(&s).bau.w.vor {
                break;
            }
            schub(&mut s, kmh * KMH);
            let (mut schief, mut quer): (f64, f64) = (0.0, 0.0);
            for t in 0..600 {
                // (to one side, then at once to the other)
                s.tick(&Eingabe { vor: 0.7, seite: if t < 300 { 1.0 } else { -1.0 }, ..NICHTS });
                schief = schief.max(neigung(&p(&s).lage(&s.sim)));
                let (v, w) = s.sim.velocity(p(&s).koerper).unwrap_or_default();
                if t > 120 && t < 300 {
                    quer = quer.max((v.length() * w.y).abs());
                }
            }
            c.check(schief < 14.0, || format!("{wer}: at {kmh} km/h it leans {schief:.0} degrees"));
            zeile += &format!("  {schief:.1}° {quer:.1}");
        }
        c.note(&format!("{wer:<16}{zeile}"));
    }
    Ok(())
}

fn aufprall(c: &mut Ctx) -> Result<(), String> {
    c.note("gegen eine Mauer: Tempo -> Rückprall (m/s), Beule (m), Motor, Reifen, geneigt");
    for a in alle() {
        let wer = name(a);
        let mut zeile = String::new();
        for kmh in [20.0, 50.0, 80.0, 130.0] {
            let (mut s, nr) = drin(a)?;
            if kmh * KMH > p(&s).bau.w.vor {
                break;
            }
            let z = -a.mass().halb[2] - 6.0;
            game2_core::welt::kiste(&mut s.sim, Vec3::new(X - 20.0, 0.0, z - 2.0), Vec3::new(X + 20.0, 5.0, z));
            schub(&mut s, kmh * KMH);
            let (mut zurueck, mut schief, mut hoch): (f64, f64, f64) = (0.0, 0.0, 0.0);
            for t in 0..360 {
                s.tick(&Eingabe { vor: if t < 60 { 0.4 } else { 0.0 }, ..NICHTS });
                let Some(q) = s.panzer().filter(|_| s.modus == Modus::ImPanzer) else { break };
                let v = s.sim.velocity(q.koerper).unwrap_or_default().0;
                zurueck = zurueck.max(v.z);
                hoch = hoch.max(v.y);
                schief = schief.max(neigung(&q.lage(&s.sim)));
            }
            let w = s.autos.wagen.get(&nr).ok_or("no car")?;
            let tief = w.delle.stoss[..w.delle.stoesse as usize].iter().map(|s| s.tief).fold(0.0f32, f32::max);
            let (motor, reifen) = s.panzer().filter(|q| q.zivil.is_some()).map_or((-1.0, 0), |q| (q.schaden.teile.iter().zip(&q.bau.module).filter(|m| m.1.teil == game2_core::bauart::Teil::Motor).map(|m| *m.0).fold(1.0, f64::min), q.schaden.reifen));
            c.check(zurueck < 2.5 + 0.03 * kmh && schief < 25.0 && hoch < 3.0 || a == Wagenart::Motorrad && schief < 50.0 && hoch < 5.0, || format!("{wer}: at {kmh} km/h it comes back with {zurueck:.1} m/s, leans {schief:.0} degrees, flies up with {hoch:.1}"));
            c.check(if kmh < 25.0 { tief < 0.25 && motor > 0.7 } else { tief > 0.06 }, || format!("{wer}: at {kmh} km/h dents of {tief:.2} m, motor {motor:.2}"));
            zeile += &format!("  {kmh:.0}: {zurueck:.1} {tief:.2} {motor:.2} {reifen:b} {schief:.0}°");
        }
        c.note(&format!("{wer:<16}{zeile}"));
    }
    Ok(())
}

fn stufe(c: &mut Ctx) -> Result<(), String> {
    c.note("mit Vollgas gegen eine Kiste von 1,1 m: so hoch kommt es (m); über einen Bordstein von 13 cm: so weit kommt es (m)");
    for a in alle() {
        let mut zahl = [0.0f64; 2];
        for (n, hoch) in [1.1, 0.13].into_iter().enumerate() {
            let (mut s, _) = drin(a)?;
            let z = -a.mass().halb[2] - 2.0;
            game2_core::welt::kiste(&mut s.sim, Vec3::new(X - if n == 0 { 0.8 } else { 20.0 }, 0.0, z - if n == 0 { 1.2 } else { 40.0 }), Vec3::new(X + if n == 0 { 0.8 } else { 20.0 }, hoch, z));
            for _ in 0..480 {
                s.tick(&Eingabe { vor: 1.0, ..NICHTS });
                let l = p(&s).lage(&s.sim);
                zahl[n] = zahl[n].max(if n == 0 { l.pos.y } else { -l.pos.z });
            }
        }
        // (what runs on tracks climbs as a tank does)
        let kette = p(&drin(a)?.0).bau.antrieb == game2_core::bauart::Antrieb::Kette;
        c.note(&format!("{:<16} {:.2}  {:.1}", name(a), zahl[0], zahl[1]));
        c.check(zahl[0] < 0.35 || kette, || format!("{}: climbs {:.2} m up a crate", name(a), zahl[0]));
        c.check(zahl[1] > a.mass().halb[2] + 4.0, || format!("{}: {:.1} m, a kerb holds it up", name(a), zahl[1]));
    }
    Ok(())
}

fn tueren(c: &mut Ctx) -> Result<(), String> {
    for a in [Wagenart::Kompakt, Wagenart::Kastenwagen, Wagenart::Stadtbus, Wagenart::Traktor, Wagenart::Bagger, Wagenart::Motorrad] {
        let (wer, h) = (name(a), a.mass().halb);
        let mauer = |s: &mut Spiel, seite: usize| {
            let (x, z) = (h[0] + 0.25, h[2] + 0.25);
            let (von, bis) = [([-x - 0.3, -12.0], [-x, 12.0]), ([x, -12.0], [x + 0.3, 12.0]), ([-x - 0.3, -z - 0.3], [x + 0.3, -z]), ([-x - 0.3, z], [x + 0.3, z + 0.3])][seite];
            game2_core::welt::kiste(&mut s.sim, Vec3::new(X + von[0], 0.0, von[1]), Vec3::new(X + bis[0], 3.0, bis[1]));
        };
        for (nr, seiten) in [&[0usize][..], &[1], &[0, 1], &[0, 1, 2], &[0, 1, 2, 3]].into_iter().enumerate() {
            let (mut s, _) = drin(a)?;
            for &m in seiten {
                mauer(&mut s, m);
            }
            s.tick(&Eingabe { benutzen: true, ..NICHTS });
            let raus = s.modus == Modus::ZuFuss;
            c.check(raus == (nr < 4), || format!("{wer}: walls {seiten:?}: out {raus}"));
            if raus {
                let q = s.figur.position - Vec3::new(X, 0.0, 0.0);
                let gut = match nr { 0 => q.x > h[0], 1 => q.x < -h[0], 2 => q.z.abs() > h[2], _ => q.z > h[2] };
                c.check(gut && q.y.abs() < 0.1, || format!("{wer}: walls {seiten:?}: he stands at {q:?}"));
            }
        }
        // (in: through a door that opens; none does between two walls)
        let (mut s, nr) = steht(a, Vec3::new(X, 0.0, 0.0), 0.0)?;
        mauer(&mut s, 0);
        c.check(s.wagen_einsteigen(nr), || format!("{wer}: one free door is not enough"));
        let (mut s, nr) = steht(a, Vec3::new(X, 0.0, 0.0), 0.0)?;
        (0..2).for_each(|m| mauer(&mut s, m));
        c.check(!s.wagen_einsteigen(nr) && s.modus == Modus::ZuFuss, || format!("{wer}: in through a wall"));
    }
    Ok(())
}

fn wechsel(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene()?;
    let arten = alle();
    let mut nr = Vec::new();
    for (k, a) in arten.iter().enumerate() {
        nr.push(s.autos.stellen(*a, 1, Iso::new(Vec3::new(X + 40.0 * (k % 6) as f64 - 100.0, 0.0, 40.0 * (k / 6) as f64 - 100.0), Quat::from_axis_angle(Vec3::Y, 0.7 * k as f64))));
    }
    lauf(&mut s, 3, &NICHTS);
    let (mut n, mut schlimmst, mut erst) = (0, 0.0f64, None);
    let ruhe = |s: &Spiel| (s.sim.len(), s.sim.joints().count(), s.dinge.len());
    for k in 0..200usize {
        let i = (7 * k + 3 * (k / 37)) % arten.len();
        let Some(l) = s.autos.wagen.get(&nr[i]).map(|w| w.lage) else { return Err(String::from("no car")) };
        s.figur.position = l.transform_point(Vec3::new(arten[i].mass().halb[0] + 1.0, 0.0, 0.0));
        if !s.wagen_einsteigen(nr[i]) {
            return Err(format!("{}: change {k}: nobody gets in", name(arten[i])));
        }
        let t0 = plat::time_us();
        lauf(&mut s, 100, &NICHTS);
        for t in 0..80 {
            s.tick(&Eingabe { vor: 1.0, seite: if t % 40 < 20 { 0.4 } else { -0.4 }, ..NICHTS });
        }
        schlimmst = schlimmst.max((plat::time_us() - t0) as f64 / 180.0);
        while schnell(&s) > 0.5 {
            s.tick(&Eingabe { bremse: true, ..NICHTS });
        }
        s.tick(&Eingabe { benutzen: true, ..NICHTS });
        n += usize::from(s.modus == Modus::ZuFuss);
        // (every other time he waits until it is a parked one again)
        if k % 2 == 1 {
            lauf(&mut s, 500, &NICHTS);
            let r = ruhe(&s);
            let e = *erst.get_or_insert(r);
            if let Some(q) = s.gefecht.as_ref().and_then(|g| g.panzer.last()) {
                let v = s.sim.velocity(q.koerper).unwrap_or_default();
                c.note(&format!("{} is still one after {k}: {:.3} m/s, {:.3}", name(arten[i]), v.0.length(), v.1.length()));
            }
            c.check(r.0 == e.0 && r.1 == e.1 && r.2 == e.2, || format!("after {k} changes {r:?} bodies, joints, things; at first {e:?}"));
        }
    }
    lauf(&mut s, 500, &NICHTS);
    c.check(n == 200, || format!("{n} of 200 times out again"));
    c.check(s.gefecht.as_ref().is_some_and(|g| g.panzer.is_empty() && g.aufstellung.is_empty()), || String::from("a vehicle is left over"));
    c.note(&format!("200 changes; {:?} bodies, joints, things; a tick while driving {schlimmst:.0} µs at most on the average of one", ruhe(&s)));
    Ok(())
}

/// (a look at it) one that was turned and stopped: how still it stands
fn ruhe(c: &mut Ctx) -> Result<(), String> {
    for a in alle() {
        let (mut s, _) = drin(a)?;
        for t in 0..80 {
            s.tick(&Eingabe { vor: 1.0, seite: if t % 40 < 20 { 0.4 } else { -0.4 }, ..NICHTS });
        }
        while schnell(&s) > 0.5 {
            s.tick(&Eingabe { bremse: true, ..NICHTS });
        }
        lauf(&mut s, 200, &NICHTS);
        let mut z = String::new();
        for _ in 0..12 {
            s.tick(&NICHTS);
            let (v, w) = s.sim.velocity(p(&s).koerper).unwrap_or_default();
            z += &format!("  {:.0} {:.0} {:.0}|{:.0} {:.0} {:.0}", 1e3 * v.x, 1e3 * v.y, 1e3 * v.z, 1e3 * w.x, 1e3 * w.y, 1e3 * w.z);
        }
        let (v, w) = s.sim.velocity(p(&s).koerper).unwrap_or_default();
        c.check(v.x.abs() + v.z.abs() < 0.02 && w.length() < 0.02, || format!("{}: it does not stand still:{z}", name(a)));
    }
    Ok(())
}

/// a drive with a wall at its end -> its sum
fn summe(a: Wagenart) -> Result<u64, String> {
    let (mut s, nr) = drin(a)?;
    game2_core::welt::kiste(&mut s.sim, Vec3::new(X - 60.0, 0.0, -90.0), Vec3::new(X + 60.0, 5.0, -88.0));
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for t in 0..1300u32 {
        s.tick(&Eingabe { vor: if t < 1000 { 1.0 } else { -1.0 }, seite: if t % 240 < 60 { 0.5 } else if t % 240 < 120 { -0.5 } else { 0.0 }, benutzen: t == 1290, ..NICHTS });
        let w = s.autos.wagen.get(&nr).ok_or("no car")?;
        for x in [w.lage.pos.x, w.lage.pos.y, w.lage.pos.z, w.lage.rot.x, w.lage.rot.w, w.delle.hoechste()] {
            h = (h ^ x.to_bits()).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    Ok(h)
}

fn gleich(c: &mut Ctx) -> Result<(), String> {
    for a in [Wagenart::Kompakt, Wagenart::Sattelzug, Wagenart::Motorrad, Wagenart::Radlader] {
        let (x, y) = (summe(a)?, summe(a)?);
        c.check(x == y, || format!("{}: two drives alike end apart: {x:016x}, {y:016x}", name(a)));
        c.note(&format!("{}: {x:016x}", name(a)));
    }
    Ok(())
}

/// the key that works a joint says what moves; so do the sheet's title and the joints' names
fn arbeit(c: &mut Ctx) -> Result<(), String> {
    use Wagenart::{Autokran, Bagger, Fahrmischer, Gabelstapler, Kipper, Maehdrescher, Radbagger, Radlader, Raupe, Sattelzug, Traktor};
    const WORTE: [(Wagenart, &str); 11] = [
        (Bagger, "am Arm arbeiten"),
        (Radbagger, "am Arm arbeiten"),
        (Autokran, "am Arm arbeiten"),
        (Kipper, "Mulde kippen"),
        (Sattelzug, "Stützen bewegen"),
        (Traktor, "Hubwerk bewegen"),
        (Fahrmischer, "Trommel drehen"),
        (Maehdrescher, "Schneidwerk bewegen"),
        (Radlader, "Schaufel bewegen"),
        (Raupe, "Schild bewegen"),
        (Gabelstapler, "Gabel bewegen"),
    ];
    let mut zahl = 0;
    for a in alle() {
        let wer = name(a);
        let (mut s, _) = drin(a)?;
        let wort = |s: &Spiel| crate::tasten::blatt(s).alle.iter().find(|g| g.tasten == "B").map(|g| g.wort.clone());
        let soll = WORTE.iter().find(|w| w.0 == a).map(|w| w.1);
        let arme = p(&s).arme();
        c.check(soll.is_some() != arme.is_empty(), || format!("{wer}: {} joints to work with, its key should say {soll:?}", arme.len()));
        c.check(wort(&s) == soll.map(crate::texte::t), || format!("{wer}: the key says {:?}, it should say {soll:?}", wort(&s)));
        let Some(soll) = soll else { continue };
        zahl += 1;
        // ---- at it: the title, the names, and what is chosen does move
        s.tick(&Eingabe { arbeit: true, ..NICHTS });
        let b = crate::tasten::blatt(&s);
        let [tun, titel, oben] = crate::tasten::arbeit(p(&s));
        c.check(p(&s).arbeitet && tun == soll && b.titel.ends_with(&format!("·  {}", crate::texte::t(titel))) && !oben.is_empty(), || format!("{wer}: at work the sheet is called {:?}", b.titel));
        c.check((titel == "Am Arm") == p(&s).bau.gelenke.iter().any(|g| g.name == "ausleger"), || format!("{wer}: {titel:?}, but has it an arm?"));
        c.check(wort(&s) == Some(crate::texte::t("fahren")), || format!("{wer}: at work the key says {:?}", wort(&s)));
        for (n, &k) in arme.iter().enumerate() {
            let (g, wie) = (p(&s).bau.gelenke[k].clone(), crate::tasten::arbeitsgelenk(p(&s), k));
            for w in [wie, tun, titel, oben] {
                c.check(!w.is_empty() && crate::texte::FENSTER.contains(&w) && crate::texte::UI_TSV.lines().any(|z| z.split('\t').next() == Some(w)), || format!("{wer}: {}: no text for {w:?}", g.name));
            }
            let vorher = p(&s).gelenke[k];
            let hin = if g.bis.max(g.von) - vorher > vorher - g.bis.min(g.von) { 1.0 } else { -1.0 };
            s.tick(&Eingabe { waffe: Some(n as u8), ..NICHTS });
            for _ in 0..90 {
                s.tick(&Eingabe { vor: hin, ..NICHTS });
            }
            let weg = (p(&s).gelenke[k] - vorher) * hin;
            c.check(weg > 0.004, || format!("{wer}: {} moved by {weg:.3}", g.name));
        }
        c.check(schnell(&s) < 0.1, || format!("{wer}: it drives while somebody works with it"));
        // (a drum turns on by itself afterwards)
        s.tick(&Eingabe { arbeit: true, ..NICHTS });
        if a == Fahrmischer {
            let k = arme[0];
            let v = p(&s).gelenke[k];
            lauf(&mut s, 60, &NICHTS);
            c.check((p(&s).gelenke[k] - v).abs() > 0.1, || format!("{wer}: its drum stands still"));
        }
        c.note(&format!("{wer:<14} B: {tun}  /  {titel}: {}", arme.iter().map(|&k| crate::tasten::arbeitsgelenk(p(&s), k)).collect::<Vec<_>>().join(", ")));
    }
    if crate::arg("--art").is_none() {
        c.check(zahl == WORTE.len(), || format!("{zahl} kinds work, {} are named", WORTE.len()));
    }
    Ok(())
}

fn zerlegt(c: &mut Ctx) -> Result<(), String> {
    use crate::bild_land::autos::{fahren::{self, Auf, Glied}, laden::{Autonetz, Licht}};
    let Some(o) = crate::arg("--munster") else {
        c.note("ohne Welt (--munster DIR) keine Modelle");
        return Ok(());
    };
    let mut da = 0;
    for a in alle() {
        let wer = name(a);
        let Some(n) = Autonetz::lesen(&o, a) else { continue };
        da += 1;
        let (z, v) = fahren::zerlegt(&n, a).ok_or_else(|| format!("{wer}: does not come apart"))?;
        let hat = |f: &dyn Fn(&Glied) -> bool| v.iter().any(|q| f(&q.0) && q.2 > 0);
        let zahl = |f: &dyn Fn(&Glied) -> bool| v.iter().filter(|q| f(&q.0)).map(|q| q.2).sum::<usize>();
        let raeder = (0..10).filter(|k| hat(&|g| *g == Glied::Rad(*k))).count();
        let laeuft = z.bau.antrieb == game2_core::bauart::Antrieb::Kette;
        // (a roller's drums look the same whichever way they are turned)
        let laeuft = laeuft || a == Wagenart::Walze;
        c.check(laeuft || raeder >= 2, || format!("{wer}: {raeder} wheels"));
        // (what a tracked one is steered with are levers)
        c.check(laeuft || hat(&|g| matches!(g, Glied::Lenkrad(_) | Glied::Rad(_)) && a == Wagenart::Motorrad || matches!(g, Glied::Lenkrad(_))), || format!("{wer}: no steering wheel"));
        for (was, l) in [("headlamps", Licht::Abblend), ("tail lamps", Licht::Schluss)] {
            c.check(hat(&|g| matches!(g, Glied::Lampe(q, _) if *q == l)), || format!("{wer}: no {was}"));
        }
        // ---- every joint has something that moves with it
        let mut leer = Vec::new();
        for (k, g) in z.bau.gelenke.iter().enumerate() {
            if zahl(&|q| matches!(q, Glied::Fest(Auf::Gelenk(n)) | Glied::Glas(Auf::Gelenk(n)) if *n as usize == k)) == 0 {
                // (a trailer's legs stand while it is on its lorry)
                if g.name != "stuetzen" {
                    leer.push(g.name.clone());
                }
            }
        }
        let zeiger = (0..2).filter(|k| hat(&|g| matches!(g, Glied::Zeiger(n, _) if n == k))).count();
        c.note(&format!("{wer:<16} {raeder} Räder, {zeiger} Zeiger, {} Stücke, {} Dreiecke, {} Gelenke{}", v.len(), zahl(&|_| true), z.bau.gelenke.len(), if leer.is_empty() { String::new() } else { format!(", ohne etwas daran: {leer:?}") }));
        c.check(leer.is_empty(), || format!("{wer}: nothing moves with {leer:?}"));
        // (what its needles point at on their painted gauges: standing, at a pace.  One that cannot go so fast shows it all the same)
        let teile = n.biegen(0, false).0;
        for (tempo, dreh) in [(0.0, 0.0), (10.0, 800.0), (36.0, 1500.0), (90.0, 2600.0)] {
            let h = game2_core::gefahren::Haltung { tempo: tempo / 3.6, drehzahl: dreh, ..Default::default() };
            let da = z.zeigt(&teile, &h);
            c.check(da[0].is_none_or(|v| (v - tempo).abs() < 2.5) && da[1].is_none_or(|v| (v - dreh).abs() < 80.0), || format!("{wer}: at {tempo} km/h and {dreh} turns its gauges show {da:.0?}"));
        }
        // (where the wheels are is where the physics has them)
        c.check(z.raeder_daneben() < 0.06, || format!("{wer}: a wheel of the model is {:.2} m beside its axle", z.raeder_daneben()));
    }
    c.check(da == alle().len(), || format!("{da} of {} models in the world", alle().len()));
    Ok(())
}
