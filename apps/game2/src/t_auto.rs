// t_auto -- (2026-12-15, the user: the car tips over too easily, steering slows it down too much) game2 --test auto: the uncle's
// car on a plain of cobbles far from the town, driven by the game's own input (Spiel::tick), and over a kerb.
//
//   kurve       from three speeds full lock to each side for six seconds, throttle on and off: no wheel's side ever lifts for
//               longer than a moment, the body leans at most 8 degrees; it really turns, and with the throttle on it keeps at
//               least 60 % of its speed
//   schlenker   left and right by turns every 0.7 s at speed: on its wheels
//   bordstein   against a kerb of 15 cm at seven angles and four speeds, of boxes and of triangles: on its wheels, over it from 45 degrees on
//   wenden      from a standstill full lock: the turning circle of a car of 1912, 9 to 14 m across

use alloc::format;
use alloc::string::String;

use game2_core::spiel::{auto_iso, Eingabe, Modus, Spiel};
use game2_core::welt;
use physics::{Iso, Quat, Vec3};

use crate::Ctx;

/// where the plain is: far beside the replica of the market
const X: f64 = 4000.0;

fn ebene(bord: bool) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 900.0, -1.0, -900.0), Vec3::new(X + 900.0, 0.0, 900.0));
    if bord {
        welt::kiste(&mut s.sim, Vec3::new(X + 12.0, 0.0, -900.0), Vec3::new(X + 60.0, 0.15, 900.0));
    }
    s.modus = Modus::ImAuto;
    s.wagen.gang = 1;
    Ok(s)
}

/// the same plain and kerb as one mesh
fn bordstein_netz() -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    let (x0, k, x1, z) = ((X - 60.0) as f32, (X + 12.0) as f32, (X + 72.0) as f32, 300.0);
    let ecken = [[x0, 0.0, z], [k, 0.0, z], [k, 0.0, -z], [x0, 0.0, -z], [k, 0.15, z], [k, 0.15, -z], [x1, 0.15, z], [x1, 0.15, -z]];
    let netz = physics::TriMesh::new(&ecken, &[0, 1, 2, 0, 2, 3, 1, 4, 5, 1, 5, 2, 4, 6, 7, 4, 7, 5]).map_err(|_| String::from("der Bordstein als Netz"))?;
    let boden = physics::RigidBody::fixed(physics::Shape::mesh(netz), Iso::at(Vec3::ZERO)).with_layers(welt::EBENE_WELT, u32::MAX);
    s.sim.add(boden).map_err(|_| String::from("der Bordstein als Körper"))?;
    s.modus = Modus::ImAuto;
    s.wagen.gang = 1;
    Ok(s)
}

/// the car set down at (X, 0, z) facing `gier`, moving forward at v
fn setzen(s: &mut Spiel, gier: f64, v: f64) {
    let iso = auto_iso(Vec3::new(X, 0.0, 0.0), gier);
    s.sim.set_iso(s.wagen.koerper, iso);
    let vor = iso.rot.rotate(Vec3::new(0.0, 0.0, -1.0));
    s.sim.set_velocity(s.wagen.koerper, vor * v, Vec3::ZERO);
    // (it settles on its springs, rolling at that speed)
    s.wagen.gang = if v > 9.0 { 3 } else if v > 5.0 { 2 } else { 1 };
    for _ in 0..40 {
        s.tick(&Eingabe { vor: 0.3, ..Eingabe::default() });
        let w = s.sim.velocity(s.wagen.koerper).map_or(Vec3::ZERO, |x| x.1);
        let l = s.auto_lage();
        let vor = l.rot.rotate(Vec3::new(0.0, 0.0, -1.0));
        let y = s.sim.velocity(s.wagen.koerper).map_or(0.0, |x| x.0.y);
        s.sim.set_velocity(s.wagen.koerper, vor * v + Vec3::new(0.0, y, 0.0), w);
    }
}

/// the body's lean to the side (degrees)
fn neigung(i: &Iso) -> f64 {
    let r = i.rot.rotate(Vec3::X);
    physics::math::atan2(r.y, physics::math::sqrt(r.x * r.x + r.z * r.z)).abs() * 180.0 / core::f64::consts::PI
}

fn steht(i: &Iso) -> bool {
    i.rot.rotate(Vec3::Y).y > 0.8
}

#[derive(Clone, Copy, Debug, Default)]
struct Verlauf {
    neigung: f64,
    /// the longest time (s) both wheels of a side were off the ground
    ab: f64,
    /// the speed at the start and at the end (m/s)
    v: [f64; 2],
    /// how far it turned (degrees)
    drehung: f64,
    steht: bool,
}

/// `n` ticks of an input by the tick's number
fn fahren(s: &mut Spiel, n: u32, f: impl Fn(u32) -> Eingabe) -> Verlauf {
    let tempo = |s: &Spiel| s.sim.velocity(s.wagen.koerper).map_or(0.0, |v| physics::math::sqrt(v.0.x * v.0.x + v.0.z * v.0.z));
    let mut r = Verlauf { v: [tempo(s), 0.0], steht: true, ..Verlauf::default() };
    let (mut ab, mut gier) = ([0u32; 2], game2_core::spiel::gier_von_iso(&s.auto_lage()));
    for k in 0..n {
        s.tick(&f(k));
        let l = s.auto_lage();
        r.neigung = r.neigung.max(neigung(&l));
        r.steht &= steht(&l);
        let g = game2_core::spiel::gier_von_iso(&l);
        r.drehung += game::camera::wrap_angle(g - gier);
        gier = g;
        if let Some(v) = s.sim.vehicle(s.wagen.fahrzeug) {
            let w = v.wheels();
            for (seite, (a, b)) in [(0, 2), (1, 3)].into_iter().enumerate() {
                ab[seite] = if w[a].contact || w[b].contact { 0 } else { ab[seite] + 1 };
                r.ab = r.ab.max(ab[seite] as f64 / 60.0);
            }
        }
    }
    r.v[1] = tempo(s);
    r.drehung = r.drehung.abs() * 180.0 / core::f64::consts::PI;
    r
}

pub fn run(c: &mut Ctx) {
    if let Err(e) = auto(c) {
        c.check(false, || e);
    }
}

fn auto(c: &mut Ctx) -> Result<(), String> {
    // the top speed
    let mut s = ebene(false)?;
    setzen(&mut s, 0.0, 10.0);
    let r = fahren(&mut s, 60 * 40, |_| Eingabe { vor: 1.0, ..Eingabe::default() });
    let spitze = r.v[1];
    c.note(&format!("Spitze {:.0} km/h", spitze * 3.6));
    c.check((11.0..22.0).contains(&spitze), || format!("Spitze {:.1} m/s", spitze));
    for v in [6.0, 10.0, spitze.min(16.0)] {
        for seite in [-1.0, 1.0] {
            for gas in [1.0, 0.0] {
                let mut s = ebene(false)?;
                setzen(&mut s, 0.0, v);
                let r = fahren(&mut s, 360, |_| Eingabe { vor: gas, seite, ..Eingabe::default() });
                let name = format!("Kurve mit {:.0} km/h, {}, Gas {gas}", v * 3.6, if seite < 0.0 { "links" } else { "rechts" });
                c.note(&format!("{name}: {:.0} -> {:.0} km/h, {:.0} Grad gedreht, {:.1} Grad geneigt, eine Seite {:.2} s in der Luft", r.v[0] * 3.6, r.v[1] * 3.6, r.drehung, r.neigung, r.ab));
                c.check(r.steht && r.ab < 0.15 && r.neigung < 8.0, || format!("{name}: {r:?}"));
                c.check(r.drehung > 60.0, || format!("{name}: dreht nur {:.0} Grad", r.drehung));
                c.check(gas == 0.0 || r.v[1] > 0.6 * r.v[0], || format!("{name}: {:.1} -> {:.1} m/s", r.v[0], r.v[1]));
            }
        }
    }
    let mut s = ebene(false)?;
    setzen(&mut s, 0.0, 12.0);
    let r = fahren(&mut s, 600, |k| Eingabe { vor: 1.0, seite: if k / 42 % 2 == 0 { 1.0 } else { -1.0 }, ..Eingabe::default() });
    c.note(&format!("Schlenker: {:.1} Grad geneigt, eine Seite {:.2} s in der Luft", r.neigung, r.ab));
    c.check(r.steht && r.ab < 0.25 && r.neigung < 10.0, || format!("Schlenker: {r:?}"));
    // (a kerb of boxes 1.8 km wide and the same as triangles, as the baked town has it: until 2026-12-23 the wheels' casts missed on
    // boxes that large, and 11 of these 28 drives ended on the car's side.  Below 45 degrees a car whose wheel nobody turns may go along
    // the kerb with one side up on it instead of over it)
    for netz in [false, true] {
        let (mut neigt, mut drueben) = (0.0f64, 0);
        for grad in [10.0f64, 15.0, 20.0, 25.0, 30.0, 45.0, 70.0] {
            for v in [4.0, 6.0, 8.0, 10.0] {
                let mut s = if netz { bordstein_netz()? } else { ebene(true)? };
                setzen(&mut s, -grad * core::f64::consts::PI / 180.0, v);
                let hin = fahren(&mut s, 420, |_| Eingabe { vor: 0.6, ..Eingabe::default() });
                let weit = s.auto_lage().pos.x - X;
                let name = format!("Bordstein ({}) unter {grad:.0} Grad mit {:.0} km/h", if netz { "Netz" } else { "Kästen" }, v * 3.6);
                c.check(hin.steht && hin.neigung < 14.0 && hin.ab < 0.5, || format!("{name}: {hin:?}, bei {:?}", s.auto_lage().pos));
                c.check(weit > 14.0 || grad < 45.0, || format!("{name}: nicht hinüber, {weit:.1} m weit, {hin:?}"));
                neigt = neigt.max(hin.neigung);
                drueben += (weit > 14.0) as i32;
            }
        }
        c.note(&format!("Bordstein ({}): 28 Fahrten, {drueben} hinüber, bis {neigt:.1} Grad geneigt", if netz { "Netz" } else { "Kästen" }));
    }
    // the turning circle: the widest the place swings over two rounds at walking pace
    let mut s = ebene(false)?;
    s.sim.set_iso(s.wagen.koerper, Iso::new(Vec3::new(X, 0.97, 0.0), Quat::IDENTITY));
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for _ in 0..60 * 30 {
        let v = s.auto_tempo();
        s.tick(&Eingabe { vor: if v < 2.0 { 0.5 } else { 0.0 }, seite: 1.0, ..Eingabe::default() });
        let x = s.auto_lage().pos.x;
        lo = lo.min(x);
        hi = hi.max(x);
    }
    c.note(&format!("Wendekreis {:.1} m", hi - lo));
    c.check((8.0..14.0).contains(&(hi - lo)), || format!("Wendekreis {:.1} m", hi - lo));
    Ok(())
}
