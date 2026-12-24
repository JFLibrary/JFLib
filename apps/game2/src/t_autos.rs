// t_autos -- (the region) game2 --test autos: the cars that were left behind (game2_core autos.rs), on a plain without a window.  Parts (--teil NAME):
//
//   daten        the kinds' numbers fit each other; a whole one's fields are its top
//   tempo        a battle tank at 40 km/h over each kind, lengthwise, across, askew: what is left of its speed, how far its front rises, what is
//                left of the car; the front goes up and comes down again, nothing is thrown about
//   stand        from a standstill, slowly: it climbs over or pushes, it does not hang
//   nochmal      over the flat one a second time, a lorry over it too
//   schieben     lorries and light vehicles push: the car slides, is dented, not flat; what that costs them
//   klemmen      a car between a wall and what pushes it: neither gets up on end
//   gross        a bus: pushed, not driven over
//   beschuss     a shell, a blast: panes, fire, burnt out
//   gleich       the same twice gives the same, to the last bit

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::autos::{self, Wagenart, NX, NZ};
use game2_core::bauart::Art;
use game2_core::spiel::{Eingabe, Spiel, DT};
use physics::math::{atan2, sqrt};
use physics::{Iso, Quat, Vec3};

use crate::t_panzer::{ebene, lage, lauf, p, X};
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

pub fn run(c: &mut Ctx) {
    let teil = crate::nur_teil();
    for (n, f) in [("daten", daten as fn(&mut Ctx) -> Result<(), String>), ("tempo", tempo), ("stand", stand), ("nochmal", nochmal), ("schieben", schieben), ("klemmen", klemmen), ("gross", gross), ("beschuss", beschuss), ("gleich", gleich)] {
        if crate::t_land_boden::dabei(teil.as_deref(), n) {
            if let Err(e) = f(c) {
                c.check(false, || format!("{n}: {e}"));
            }
        }
    }
}

/// a vehicle on the plain facing -z, a car `weit` before its front, turned by `grad` (0: it looks the same way), `seit` beside its line
pub fn aufbau(art: Art, auto: Wagenart, weit: f64, grad: f64, seit: f64) -> Result<Spiel, String> {
    let mut s = ebene()?;
    let o = (Vec3::new(X, 0.0, 0.0), 0.0);
    s.panzer_dazu(art, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 30, &NICHTS);
    if let Some(v) = crate::arg("--stell") {
        let v: Vec<f64> = v.split(',').filter_map(|z| z.parse().ok()).collect();
        if let [hebt, haelt, hoechstens, zaeh, kostet, kippt, hart, mit] = v[..] {
            s.autos.stell = autos::Stell { hebt, haelt, hoechstens, zaeh, kostet, kippt, hart, mit };
        }
    }
    let halb = p(&s).bau.halb.z + p(&s).bau.mitte.z;
    let rot = Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI + grad * crate::t_panzer::GRAD);
    s.autos.stellen(auto, 2, Iso::new(Vec3::new(X + seit, 0.0, -halb - weit), rot));
    Ok(s)
}

/// its speed on (m/s)
pub fn anschieben(s: &mut Spiel, v: f64) {
    let k = p(s).koerper;
    s.sim.set_velocity(k, Vec3::new(0.0, 0.0, -v), Vec3::ZERO);
    if let Some(q) = s.gefecht.as_mut().and_then(|g| g.panzer.first_mut()) {
        q.fahrt = v;
    }
}

struct Fahrt {
    /// the speed at the beginning, the least of it until it is past the car, ten metres behind it
    vor: f64,
    min: f64,
    danach: f64,
    /// its front's highest and lowest pitch (degrees), how high its middle came, its lean
    nick: [f64; 2],
    hoch: f64,
    wank: f64,
    /// how far the car went along
    weg: f64,
    /// the speed every tenth of a second
    v: Vec<f64>,
    takte: u32,
    vorbei: bool,
}

fn rollen(s: &mut Spiel, tempo: f64, gas: f64, takte: u32) -> Fahrt {
    if tempo > 0.0 {
        anschieben(s, tempo);
    }
    let y0 = lage(s).pos.y;
    let mut f = Fahrt { vor: tempo, min: f64::MAX, danach: 0.0, nick: [0.0; 2], hoch: 0.0, wank: 0.0, weg: 0.0, v: Vec::new(), takte: 0, vorbei: false };
    let lang = p(s).bau.halb.z;
    let ort = |s: &Spiel| s.autos.wagen.values().next().map_or(Vec3::ZERO, |w| w.lage.pos);
    let von = ort(s);
    for t in 0..takte {
        s.tick(&Eingabe { vor: gas, ..NICHTS });
        let l = lage(s);
        let v = s.sim.velocity(p(s).koerper).map_or(Vec3::ZERO, |v| v.0);
        let g = sqrt(v.x * v.x + v.z * v.z);
        f.min = f.min.min(g);
        let n = l.rot.rotate(Vec3::Z).y;
        let nick = atan2(n, 1.0) / crate::t_panzer::GRAD;
        f.nick = [f.nick[0].max(nick), f.nick[1].min(nick)];
        f.hoch = f.hoch.max(l.pos.y - y0);
        f.wank = f.wank.max(crate::t_panzer::neigung(&l));
        if t % 6 == 0 {
            f.v.push(g);
        }
        f.takte = t;
        let hinten = s.autos.wagen.values().all(|w| l.pos.z + lang < w.lage.pos.z - w.art.mass().halb[2].max(1.0) - 1.0);
        if hinten {
            f.danach = g;
            f.vorbei = true;
            break;
        }
    }
    f.weg = (ort(s) - von).length();
    f
}

fn rest(s: &Spiel) -> (f64, f64) {
    let w = s.autos.wagen.values().next();
    w.map_or((0.0, 0.0), |w| {
        let h = &w.delle.h;
        (h.iter().flatten().fold(0.0f32, |a, b| a.max(*b)) as f64, h.iter().flatten().map(|v| *v as f64).sum::<f64>() / (NX * NZ) as f64)
    })
}

/// its fields as digits (decimetres), its front at the top
pub fn malen(d: &autos::Delle) -> String {
    let mut o = String::new();
    for k in (0..NZ).rev() {
        o.push_str("      ");
        for i in (0..NX).rev() {
            o.push_str(&format!("{:4.2} ", d.h[k][i]));
        }
        o.push('\n');
    }
    o
}

fn daten(c: &mut Ctx) -> Result<(), String> {
    for a in Wagenart::ALLE {
        let m = a.mass();
        c.check(m.profil.windows(2).all(|p| p[0][0] < p[1][0]) && m.profil[0][0] == -1.0 && m.profil[m.profil.len() - 1][0] == 1.0, || format!("{}: die Linie seiner Oberkante", m.name));
        c.check(m.achsen[0] < m.achsen[1] && m.achsen.iter().all(|z| z.abs() < m.halb[2]) && m.rad > 0.25 && m.rad < 0.9, || format!("{}: die Achsen", m.name));
        c.check((0..NZ).all(|k| (0..NX).all(|i| m.bleibt(i, k) < m.oben(m.mitte(i, k)[1] / m.halb[2]) + 0.05)) || a == Wagenart::Motorrad, || format!("{}: was bleibt, liegt über seiner Oberkante", m.name));
        c.check(m.weich() > 0.1, || format!("{}: nichts Weiches", m.name));
        c.check(autos::kasten(a).is_some(), || format!("{}: kein Körper", m.name));
    }
    Ok(())
}

const KMH: f64 = 1.0 / 3.6;

fn tempo(c: &mut Ctx) -> Result<(), String> {
    let genau = crate::flag("--genau");
    for a in Wagenart::ALLE.into_iter().filter(|a| !a.mass().gross) {
        for (n, grad, seit) in [("längs", 0.0, 1.3), ("mitten", 0.0, 0.0), ("quer", 90.0, 0.0), ("schräg", 35.0, 0.9)] {
            let mut s = aufbau(Art::Leopard, a, 7.0, grad, seit)?;
            let f = rollen(&mut s, 40.0 * KMH, 1.0, 900);
            let (h, m) = rest(&s);
            let bleibt = f.min / f.vor;
            c.note(&format!("{:18} {n:7} 40 -> {:4.1} km/h ({:3.0} %), dahinter {:4.1}; Bug {:+4.1} {:+5.1} Grad, hebt sich {:.2} m, neigt {:4.1}; bleibt {h:.2} m hoch, im Mittel {m:.2}, {:.1} m weiter; {:.1} s", a.mass().name, f.min / KMH, 100.0 * bleibt, f.danach / KMH, f.nick[0], f.nick[1], f.hoch, f.wank, f.weg, f.takte as f64 * DT));
            if genau {
                c.note(&format!("km/h je Zehntel: {}", f.v.iter().map(|v| format!("{:.0}", v / KMH)).collect::<Vec<_>>().join(" ")));
                if let Some(w) = s.autos.wagen.values().next() {
                    crate::out(&malen(&w.delle));
                }
            }
            let soll = if a == Wagenart::Motorrad { [0.80, 1.01] } else { [0.35, 0.86] };
            c.check(f.vorbei, || format!("{} {n}: er bleibt stehen", a.mass().name));
            c.check(bleibt > soll[0] && bleibt < soll[1], || format!("{} {n}: von 40 km/h bleiben {:.0} %", a.mass().name, 100.0 * bleibt));
            // (one track on a high van lifts that side)
            c.check(f.wank < 27.0 && f.hoch < 1.3, || format!("{} {n}: er neigt sich {:.0} Grad, hebt sich {:.2} m", a.mass().name, f.wank, f.hoch));
        }
    }
    Ok(())
}

fn stand(c: &mut Ctx) -> Result<(), String> {
    for (art, a) in [(Art::Leopard, Wagenart::Kleinwagen), (Art::Leopard, Wagenart::Van), (Art::Leopard, Wagenart::Kastenwagen), (Art::Puma, Wagenart::Kompakt)] {
        for (n, grad) in [("längs", 0.0), ("quer", 90.0)] {
            let mut s = aufbau(art, a, 0.8, grad, 0.0)?;
            let f = rollen(&mut s, 0.0, 1.0, 60 * 30);
            let (h, m) = rest(&s);
            c.note(&format!("{} {} {n}: aus dem Stand in {:.1} s darüber, Bug bis {:.0} Grad, hebt sich {:.2} m; es bleibt {h:.2} m hoch, im Mittel {m:.2}", art.name(), a.mass().name, f.takte as f64 * DT, f.nick[0], f.hoch));
            c.check(f.vorbei, || format!("{} {} {n}: er kommt nicht darüber", art.name(), a.mass().name));
            c.check(f.wank < 25.0, || format!("{} {} {n}: er neigt sich {:.0} Grad", art.name(), a.mass().name, f.wank));
        }
    }
    Ok(())
}

fn nochmal(c: &mut Ctx) -> Result<(), String> {
    let mut s = aufbau(Art::Leopard, Wagenart::Kompakt, 7.0, 0.0, 0.0)?;
    let eins = rollen(&mut s, 40.0 * KMH, 1.0, 900);
    let vorher = rest(&s).1;
    // (back over it)
    lauf(&mut s, 240, &Eingabe { bremse: true, ..NICHTS });
    let mut t = 0;
    while lage(&s).pos.z < 12.0 && t < 60 * 40 {
        s.tick(&Eingabe { vor: -1.0, ..NICHTS });
        t += 1;
    }
    c.check(t < 60 * 40, || format!("rückwärts kommt er nicht wieder darüber ({:.1} m)", lage(&s).pos.z));
    let zwei = rest(&s).1;
    c.check(zwei <= vorher + 1e-6 && zwei > 0.15, || format!("nach dem zweiten Mal ist es {zwei:.2} m hoch, vorher {vorher:.2}"));
    lauf(&mut s, 200, &Eingabe { bremse: true, ..NICHTS });
    let nr = s.autos.wagen.keys().next().copied().ok_or("kein Auto")?;
    c.check(!s.autos.wagen[&nr].wach, || String::from("das flache Auto kommt nicht zur Ruhe"));
    // ---- a lorry over what is left
    let platt = s.autos.wagen[&nr].clone();
    let mut l = aufbau(Art::LkwZwei, Wagenart::Kompakt, 7.0, 0.0, 0.0)?;
    let q = l.autos.wagen.values_mut().next().ok_or("kein Auto")?;
    let mut flach = (*platt.delle).clone();
    for h in flach.h.iter_mut().flatten() {
        *h = h.min(0.42);
    }
    q.delle = alloc::sync::Arc::new(flach);
    let f = rollen(&mut l, 30.0 * KMH, 1.0, 900);
    c.note(&format!("ein Lkw über das platte Auto: 30 -> {:.1} km/h, hebt sich {:.2} m, neigt sich {:.0} Grad; das erste Mal {:.0} %, mittlere Höhe {vorher:.2}, dann {zwei:.2} m", f.min / KMH, f.hoch, f.wank, 100.0 * eins.min / eins.vor));
    c.check(f.vorbei && f.min > 0.4 * f.vor && f.hoch > 0.05, || format!("der Lkw über das platte Auto: {:.1} km/h, {:.2} m", f.min / KMH, f.hoch));
    Ok(())
}

fn schieben(c: &mut Ctx) -> Result<(), String> {
    for (art, a) in [(Art::LkwZwei, Wagenart::Kompakt), (Art::Jeep, Wagenart::Kompakt), (Art::Boxer, Wagenart::Van), (Art::Bmp2, Wagenart::Kombi)] {
        for (n, grad, seit) in [("längs", 0.0, 0.0), ("quer", 90.0, 0.0), ("versetzt", 0.0, 1.1)] {
            let mut s = aufbau(art, a, 7.0, grad, seit)?;
            let von = s.autos.wagen.values().next().map_or(Vec3::ZERO, |w| w.lage.pos);
            anschieben(&mut s, 40.0 * KMH);
            let mut min = f64::MAX;
            for _ in 0..240 {
                s.tick(&Eingabe { vor: 1.0, ..NICHTS });
                let v = s.sim.velocity(p(&s).koerper).map_or(0.0, |v| v.0.length());
                min = min.min(v);
            }
            let w = s.autos.wagen.values().next().ok_or("kein Auto")?;
            let weg = (w.lage.pos - von).length();
            let d = &w.delle;
            c.note(&format!("{} gegen {} {n}: 40 -> {:.0} km/h; das Auto geht {weg:.1} m mit, {} Beulen, die tiefste {:.2} m, Höhe {:.2}, Scheiben {:04b}, {:.0} Grad gekippt", art.name(), a.mass().name, min / KMH, d.stoesse, d.stoss.iter().fold(0.0f32, |a, b| a.max(b.tief)), d.hoechste(), d.glas, crate::t_panzer::neigung(&w.lage)));
            c.check(weg > 1.0 && d.stoesse > 0, || format!("{} gegen {} {n}: {weg:.1} m, {} Beulen", art.name(), a.mass().name, d.stoesse));
            c.check(d.hoechste() > 0.55 * a.mass().halb[1], || format!("{} drückt {} platt", art.name(), a.mass().name));
            c.check(min < 0.97 * 40.0 * KMH, || format!("{} gegen {} {n}: es kostet ihn nichts", art.name(), a.mass().name));
        }
    }
    Ok(())
}

fn klemmen(c: &mut Ctx) -> Result<(), String> {
    for (art, a) in [(Art::Boxer, Wagenart::Kleinwagen), (Art::LkwZwei, Wagenart::Kompakt), (Art::Jeep, Wagenart::Kleinwagen), (Art::Boxer, Wagenart::Kastenwagen), (Art::Bmp2, Wagenart::Limousine), (Art::Leopard, Wagenart::Kombi)] {
        for (n, grad, seit) in [("längs", 0.0, 0.3), ("quer", 90.0, 0.0), ("schräg", 40.0, 0.8)] {
            let mut s = aufbau(art, a, 6.0, grad, seit)?;
            let ort = s.autos.wagen.values().next().map_or(Vec3::ZERO, |w| w.lage.pos);
            let wand = physics::RigidBody::fixed(physics::Shape::cuboid(Vec3::new(20.0, 4.0, 0.5)), Iso::at(Vec3::new(ort.x, 4.0, ort.z - 5.5))).with_layers(game2_core::welt::EBENE_WELT, u32::MAX);
            s.sim.add(wand).map_err(|e| format!("{e:?}"))?;
            anschieben(&mut s, 35.0 * KMH);
            let y0 = lage(&s).pos.y;
            let (mut kippt, mut hoch, mut auto) = (0.0f64, 0.0f64, 0.0f64);
            for _ in 0..60 * 9 {
                s.tick(&Eingabe { vor: 1.0, ..NICHTS });
                let l = lage(&s);
                (kippt, hoch) = (kippt.max(crate::t_panzer::neigung(&l)), hoch.max(l.pos.y - y0));
                auto = auto.max(s.autos.wagen.values().next().map_or(0.0, |w| crate::t_panzer::neigung(&w.lage)));
            }
            // (it gets away again)
            let von = lage(&s).pos;
            for t in 0..60 * 6 {
                s.tick(&Eingabe { vor: -1.0, ..NICHTS });
                if t % 30 == 0 && crate::flag("--genau") {
                    let (q, w) = (p(&s), s.autos.wagen.values().next());
                    crate::out(&format!("    {:.1} s: {:.2?} neigt sich {:.0}, {} Räder tragen, Fahrt {:.2}, {:.2} m/s; Auto {:.2} m hoch, {:.2?}, wach {:?}\n", t as f64 * DT, lage(&s).pos.to_array(), crate::t_panzer::neigung(&lage(&s)), q.ketten.iter().flat_map(|k| &k.rollen).filter(|r| r.traegt).count(), q.fahrt, s.sim.velocity(q.koerper).map_or(0.0, |v| v.0.length()), w.map_or(0.0, |w| w.delle.hoechste()), w.map_or([0.0; 3], |w| w.lage.pos.to_array()), w.map(|w| w.wach)));
                }
            }
            let weg = (lage(&s).pos - von).length();
            c.check(weg > 5.0, || format!("{} kommt von {} {n} nicht mehr los: {weg:.1} m", art.name(), a.mass().name));
            let w = s.autos.wagen.values().next().ok_or("kein Auto")?;
            c.note(&format!("{} klemmt {} {n} an eine Wand: er neigt sich {kippt:.0} Grad, hebt sich {hoch:.2} m; das Auto {auto:.0} Grad, am Ende {:.0}, {:.2} m hoch", art.name(), a.mass().name, crate::t_panzer::neigung(&w.lage), w.delle.hoechste()));
            let darf = if autos::walzt(&p(&s).bau) { [28.0, 1.4] } else { [22.0, 0.75] };
            c.check(kippt < darf[0] && hoch < darf[1], || format!("{} klettert an {} {n} hoch: {kippt:.0} Grad, {hoch:.2} m", art.name(), a.mass().name));
            c.check(auto < 62.0 && crate::t_panzer::neigung(&w.lage) < 40.0, || format!("{} {n} stellt sich auf: {auto:.0} Grad, am Ende {:.0}", a.mass().name, crate::t_panzer::neigung(&w.lage)));
        }
    }
    Ok(())
}

fn gross(c: &mut Ctx) -> Result<(), String> {
    for (a, grad) in [(Wagenart::Stadtbus, 90.0), (Wagenart::Koffer, 0.0)] {
        let mut s = aufbau(Art::Leopard, a, 7.0, grad, 0.0)?;
        let von = s.autos.wagen.values().next().map_or(Vec3::ZERO, |w| w.lage.pos);
        let f = rollen(&mut s, 40.0 * KMH, 1.0, 300);
        let w = s.autos.wagen.values().next().ok_or("kein Auto")?;
        let weg = (w.lage.pos - von).length();
        c.note(&format!("Leopard gegen {}: 40 -> {:.0} km/h, {weg:.1} m geschoben, {} Beulen, {:.0} Grad gekippt", a.mass().name, f.min / KMH, w.delle.stoesse, crate::t_panzer::neigung(&w.lage)));
        c.check(weg > 1.5 && w.delle.stoesse > 0 && f.min < 0.9 * f.vor, || format!("{}: {weg:.1} m, {} Beulen", a.mass().name, w.delle.stoesse));
    }
    Ok(())
}

fn beschuss(c: &mut Ctx) -> Result<(), String> {
    let mut s = aufbau(Art::Leopard, Wagenart::Limousine, 30.0, 40.0, 0.0)?;
    let o = s.autos.wagen.values().next().map_or(Vec3::ZERO, |w| w.lage.pos);
    let Spiel { autos, sim, laute, .. } = &mut s;
    autos.beschuss(sim, None, o + Vec3::new(0.0, 0.1, 6.0), Vec3::Z, 8.0, 1.0, laute);
    lauf(&mut s, 120, &NICHTS);
    let w = s.autos.wagen.values().next().ok_or("kein Auto")?;
    c.check(w.delle.glas == 15 && w.delle.feuer == 0.0 && w.delle.brand == 0.0, || format!("in 4 m Abstand: Scheiben {:04b}, Feuer {}", w.delle.glas, w.delle.feuer));
    let Spiel { autos, sim, laute, .. } = &mut s;
    autos.beschuss(sim, None, o + Vec3::new(0.0, 0.6, 0.0), Vec3::new(0.0, 0.0, -1.0), 6.0, 1.0, laute);
    lauf(&mut s, 60 * 45, &NICHTS);
    let w = s.autos.wagen.values().next().ok_or("kein Auto")?;
    c.check(w.delle.brand == 1.0 && w.delle.feuer == 0.0 && w.delle.reifen == 15, || format!("ein Treffer: Brand {}, Feuer {}", w.delle.brand, w.delle.feuer));
    c.check((w.lage.pos - o).length() < 6.0 && w.lage.pos.y.abs() < 0.3, || format!("es liegt {:.1} m weiter, {:.2} m hoch", (w.lage.pos - o).length(), w.lage.pos.y));
    Ok(())
}

/// everything about them as one number
pub fn summe(s: &Spiel) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    let mut dazu = |v: u64| h = (h ^ v).wrapping_mul(0x100_0000_01B3);
    for (nr, w) in &s.autos.wagen {
        dazu((nr.0 as u64) << 32 | nr.1 as u64);
        for v in [w.lage.pos.x, w.lage.pos.y, w.lage.pos.z, w.lage.rot.x, w.lage.rot.y, w.lage.rot.z, w.lage.rot.w] {
            dazu(v.to_bits());
        }
        for v in w.delle.h.iter().flatten().chain(w.delle.weg.iter().flatten().flatten()).chain(w.delle.stoss.iter().flat_map(|s| s.ort.iter().chain(&s.hin).chain([&s.tief]))) {
            dazu(v.to_bits() as u64);
        }
        dazu((w.delle.glas as u64) << 8 | w.delle.reifen as u64);
    }
    for q in s.gefecht.iter().flat_map(|g| &g.panzer) {
        let l = q.lage(&s.sim);
        for v in [l.pos.x, l.pos.y, l.pos.z, l.rot.x, l.rot.w] {
            dazu(v.to_bits());
        }
    }
    h
}

fn gleich(c: &mut Ctx) -> Result<(), String> {
    let lauf = || -> Result<u64, String> {
        let mut s = aufbau(Art::Leopard, Wagenart::Kombi, 7.0, 25.0, 0.6)?;
        s.autos.stellen(Wagenart::Kleinwagen, 1, Iso::new(Vec3::new(X + 0.8, 0.0, -20.0), Quat::from_axis_angle(Vec3::Y, 0.4)));
        s.autos.stellen(Wagenart::Van, 1, Iso::new(Vec3::new(X - 1.8, 0.0, -21.0), Quat::from_axis_angle(Vec3::Y, 1.9)));
        rollen(&mut s, 40.0 * KMH, 1.0, 600);
        Ok(summe(&s))
    };
    let (a, b) = (lauf()?, lauf()?);
    c.note(&format!("Summe {a:016x}"));
    c.check(a == b, || format!("zwei Läufe: {a:016x} und {b:016x}"));
    Ok(())
}
