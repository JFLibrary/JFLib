// t_spuren -- game2 --test spuren: what vehicles leave on the ground (spuren.rs), in numbers, without a picture: on the training area's ground
//
//   straight on, turns, on the spot, backwards: flat is what lay under a track or a wheel at some moment, all of it, and nothing beside it; the smaller
//   the number of strips the better; a hull only brushes
//   hours of driving stay small: old strips are put together, what they pressed stays pressed
//   a man's way stands up again

use alloc::format;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Antrieb, Bauart};
use game2_core::munster::Gelaende;
use physics::math::sincos;
use physics::{Iso, Quat, Vec3};

use crate::spuren::{weich, Spuren};
use crate::Ctx;

/// a way: places, the yaw at each
type Weg = Vec<(f64, f64, f64)>;

fn weg(teile: &[(f64, f64)], x: f64, z: f64, gier: f64) -> Weg {
    let (mut x, mut z, mut w) = (x, z, gier);
    let mut p = alloc::vec![(x, z, w)];
    for &(m, dreht) in teile {
        // (metres, how much it turns altogether; no metres: on the spot; less than none: backwards)
        let n = ((m.abs() / 0.2) as usize).max((dreht.abs() / 0.02) as usize).max(1);
        for _ in 0..n {
            w += dreht / n as f64;
            let (s, c) = sincos(w);
            (x, z) = (x + m / n as f64 * s, z + m / n as f64 * c);
            p.push((x, z, w));
        }
    }
    p
}

struct Fahrt {
    /// per moment and contact: the two ends of what touched the ground, half its breadth
    sohlen: Vec<([f64; 2], [f64; 2], f64)>,
}

impl Fahrt {
    /// how far a place lies outside of all that ever touched the ground (m; below 0: within)
    fn abstand(&self, x: f64, z: f64) -> f64 {
        self.sohlen.iter().map(|(a, b, halb)| {
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l = physics::math::sqrt(dx * dx + dz * dz).max(1e-6);
            let (dx, dz) = (dx / l, dz / l);
            let (px, pz) = (x - a[0], z - a[1]);
            let (t, q) = (px * dx + pz * dz, (pz * dx - px * dz).abs());
            (q - halb).max(-t).max(t - l)
        }).fold(f64::MAX, f64::min)
    }
}

fn fahren(s: &mut Spuren, g: &Gelaende, b: &Bauart, art: usize, w: &Weg) -> Fahrt {
    let mut f = Fahrt { sohlen: Vec::new() };
    let halb = 0.5 * b.breite;
    for &(x, z, gier) in w {
        let l = Iso::new(Vec3::new(x, g.hoehe(x, z), z), Quat::from_axis_angle(Vec3::Y, gier));
        s.fahren(g, &[(art, l, false)]);
        let mut an = |x: f64, z0: f64, z1: f64| { let (a, b) = (l.transform_point(Vec3::new(x, 0.0, z0)), l.transform_point(Vec3::new(x, 0.0, z1))); f.sohlen.push(([a.x, a.z], [b.x, b.z], halb)); };
        for seite in [-1.0, 1.0] {
            if b.antrieb == Antrieb::Kette {
                an(seite * b.spur, b.achsen[b.n() - 1].min(b.achsen[0]) - 0.12, b.achsen[0].max(b.achsen[b.n() - 1]) + 0.12);
            } else {
                for i in [0, b.n() - 1] {
                    an(seite * b.spur_je.get(i).copied().unwrap_or(b.spur), b.achsen[i] - 0.17, b.achsen[i] + 0.17);
                }
            }
        }
    }
    f
}

pub fn run(c: &mut Ctx) {
    let arten = match Bauart::alle() {
        Ok(a) => a,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let g = crate::app::munster_gelaende();
    // ---- an open stretch of the heath: 120 x 120 m without concrete
    let Some((ox, oz)) = (0..400).map(|i| (-820.0 + 37.0 * (i % 20) as f64, -820.0 + 37.0 * (i / 20) as f64)).find(|o| (0..625).all(|i| weich(&g, o.0 + 5.0 * (i % 25) as f64 - 60.0, o.1 + 5.0 * (i / 25) as f64 - 60.0) && g.spiegel(o.0 + 5.0 * (i % 25) as f64 - 60.0, o.1 + 5.0 * (i / 25) as f64 - 60.0).is_none())) else {
        c.check(false, || "keine freie Fläche".into());
        return;
    };
    let kette = arten.iter().position(|b| b.antrieb == Antrieb::Kette && b.spur > 1.0 && b.luft.is_none());
    let rad = arten.iter().position(|b| b.antrieb == Antrieb::Rad && b.spur_je.first().is_some_and(|s| *s > 0.7) && b.luft.is_none() && b.gezogen.is_none() && b.n() == 2);
    let (Some(kette), Some(rad)) = (kette, rad) else {
        c.check(false, || "kein Ketten- oder Radfahrzeug".into());
        return;
    };
    for (art, wer) in [(kette, "Kette"), (rad, "Rad")] {
        let b: &Arc<Bauart> = &arten[art];
        for (name, teile, hoechstens) in [("geradeaus", &[(80.0, 0.0)][..], 6), ("Kurve", &[(20.0, 0.0), (30.0, 2.0), (20.0, 0.0)][..], 460), ("auf der Stelle", &[(12.0, 0.0), (0.0, 1.9), (12.0, 0.0)][..], 260), ("zurück", &[(25.0, 0.0), (-20.0, 0.5)][..], 260)] {
            // (a wheeled one does not turn on the spot)
            if wer == "Rad" && name == "auf der Stelle" {
                continue;
            }
            let mut s = Spuren::ohne_bild(&arten);
            let f = fahren(&mut s, &g, b, art, &weg(teile, ox - 30.0, oz - 30.0, 0.7));
            let (mut unter, mut unter_flach, mut neben, mut neben_flach) = (0, 0, 0, 0);
            // (a raster of 0.31 m over all of it)
            for i in 0..330 * 330 {
                let (x, z) = (ox - 51.0 + 0.31 * (i % 330) as f64, oz - 51.0 + 0.31 * (i / 330) as f64);
                let d = f.abstand(x, z);
                if d < -0.09 {
                    unter += 1;
                    unter_flach += usize::from(s.flach(x, z)[0] > 0.5);
                } else if d > 0.16 && d < 3.0 {
                    neben += 1;
                    neben_flach += usize::from(s.flach(x, z)[0] > 0.05);
                }
            }
            let zahl = s.zahl()[0];
            c.note(&format!("{wer}, {name}: {zahl} Striche; {unter_flach} von {unter} Stellen unter ihr flach, {neben_flach} von {neben} daneben"));
            // (between two pictures of a turn a corner of what touched the ground may be cut off by a hand's breadth; a wheel is hardly broader)
            c.check(unter > 30 && unter_flach as f64 > if wer == "Rad" { 0.90 } else { 0.985 } * unter as f64 && neben_flach as f64 <= 0.004 * neben as f64, || format!("{wer}, {name}: {unter_flach} von {unter} flach, {neben_flach} von {neben} daneben"));
            c.check(zahl <= hoechstens, || format!("{wer}, {name}: {zahl} Striche, höchstens {hoechstens}"));
        }
    }
    // ---- the hull only brushes
    let b = &arten[kette];
    let mut s = Spuren::ohne_bild(&arten);
    fahren(&mut s, &g, b, kette, &weg(&[(40.0, 0.0)], ox, oz - 20.0, 0.0));
    let [flach, streift] = s.flach(ox, oz);
    c.check(flach < 0.02 && streift > 0.5, || format!("unter der Wanne: flach {flach}, gestreift {streift}"));
    // ---- a long day: thousands of turns.  It stays small, and flat stays flat
    let mut s = Spuren::ohne_bild(&arten);
    let runden = if c.quick { 6 } else { 24 };
    let mut alle: Vec<(f64, f64)> = Vec::new();
    let mut meiste = 0;
    let t0 = plat::time_us();
    let mut laengste = 0;
    for r in 0..runden {
        let mut teile = Vec::new();
        for k in 0..90 {
            let w = |n: i64| game2_core::munster::wurf(r * 100 + k, n, 77);
            teile.push((6.0 + 10.0 * w(0), 1.6 * (w(1) - 0.5)));
        }
        let p = weg(&teile, ox, oz, r as f64);
        // (it goes on inside the free stretch: what leaves it comes in on the other side, which is a jump)
        let um = |v: f64, o: f64| { let t = (v - o + 60.0) / 120.0; o - 60.0 + 120.0 * (t - t as i64 as f64 + if t < 0.0 { 1.0 } else { 0.0 }) };
        let p: Weg = p.into_iter().map(|(x, z, w)| (um(x, ox), um(z, oz), w)).collect();
        for q in p.iter().step_by(97) {
            let (sn, cs) = sincos(q.2);
            alle.push((q.0 + b.spur * cs, q.1 - b.spur * sn));
        }
        for &(x, z, gier) in &p {
            let t = plat::time_us();
            s.fahren(&g, &[(kette, Iso::new(Vec3::new(x, g.hoehe(x, z), z), Quat::from_axis_angle(Vec3::Y, gier)), false)]);
            laengste = laengste.max(plat::time_us() - t);
        }
        meiste = meiste.max(s.zahl()[0]);
    }
    let da = alle.iter().filter(|q| s.flach(q.0, q.1)[0] > 0.4).count();
    c.note(&format!("{runden} Runden zu einem Kilometer: {} Striche, höchstens {meiste}; {da} von {} Stellen flach; {}; {:.1} s gerechnet, ein Bild höchstens {:.1} ms", s.zahl()[0], alle.len(), s.stand(), (plat::time_us() - t0) as f64 / 1e6, laengste as f64 / 1000.0));
    c.check(meiste <= 112_000 && da as f64 > 0.97 * alle.len() as f64, || format!("{meiste} Striche, {da} von {} flach", alle.len()));
    // ---- a man walks 30 m, his way is gone after a while
    let mut s = Spuren::ohne_bild(&arten);
    for k in 0..60 {
        let (x, z) = (ox + 0.5 * k as f64, oz);
        s.gehen(&g, &[Some(Vec3::new(x, g.hoehe(x, z), z))], 0.33 * k as f64);
    }
    let erst = s.zahl()[1];
    s.gehen(&g, &[None], 60.0);
    let halb = s.zahl()[1];
    s.gehen(&g, &[None], 140.0);
    c.check(erst > 40 && halb == erst && s.zahl()[1] == 0, || format!("die Spur eines Mannes: {erst} Schritte, nach 40 s {halb}, nach zwei Minuten {}", s.zahl()[1]));
}
