// t_grenzen -- (before wave 5, S31) game2 --test grenzen: the figure walks and runs, and the car drives, across the borders
// of the baked world's cells without catching on them (docs/GAME2.md "Vor Welle 5: die ganze Stadt").  Each cell has a
// collision mesh of its own; where two meet, the edges on the border are flat for the character controller only when the
// baker marked them so (physics::active_edge_flags over both sides).  Until S31 the town's ground was plates whose side faces
// met at the borders: about 80 % of the edges there were active.
//
// The crossings are found, not listed (none within a metre of a corner of four cells: a crate sliding along a border line
// over such a corner jumps, 1.3 m/s up, an open point of S31): along every border line of the cells around the quarter (in a world of the whole town
// those szene::zellen_laden takes, the same play's world), straight stretches across it where the ground is flat (rays down
// every 20 cm on the line and beside it give one height, its normal up) and nothing stands in the way (rays along it at knee,
// hip and head height, and beside it, and a box over the whole corridor from 3 cm above the floor that touches nothing, the
// people and the car as well as the world: someone at the tram stop pushed the figure 18 cm aside, in the world before S31
// and after it alike); up to eight for the figure (24 m) and three for the car (60 m, wider and higher).  On
// each the figure walks and runs from a standstill, the car drives at full throttle; near the border (2 m either side for the
// figure, 6 m for the car) nothing may change that a flat floor would not change:
//
//   the figure   on the ground every tick, the feet within 3 mm of their height on the stretch, its ground's normal within 1 degree
//                of up, its speed at least 97 % of its steady speed on the stretch, at most 3 cm off the line
//   the car      no tick slower than the one before (full throttle), the chassis' height and pitch as on the stretch before
//                the border (within 3 mm and 0.2 degrees)
//   a crate      (a dynamic box of 60 x 30 x 60 cm without friction, sliding at 3 m/s on each of the figure's stretches) within
//                1 m of the border no vertical speed above 10 cm/s, no turn above 1 rad/s, no loss of speed above 1 % (where
//                two cells' bodies meet it hops by up to 5 cm/s and 0.5 rad/s, without losing speed).  The
//                figure (a character controller) and the car (wheels as rays) do not touch the edges themselves; a body
//                sliding on the floor does: in the world before S31 the active edges on the borders (80 % of them) caught
//                it (the numbers in docs/GAME2.md "Vor Welle 5: die ganze Stadt")
//
// The numbers of each crossing go into the output (notes), so a run before and after a change compares them.

use alloc::format;
use alloc::vec::Vec;

use game2_core::spiel::{Eingabe, Modus, Spiel};
use game2_core::welt::{EBENE_AUTO, EBENE_LEUTE, EBENE_TUER, EBENE_WELT};
use physics::{CharacterState, Filter, Iso, Quat, RigidBody, Shape, Vec3};

use crate::Ctx;

/// a stretch across a border: its start, its unit direction (x, z), its length, the floor's height, where the border lies
/// along it (metres from the start)
#[derive(Clone, Copy, Debug)]
struct Strecke {
    a: Vec3,
    d: Vec3,
    laenge: f64,
    hoehe: f64,
    grenze: f64,
}

/// the floor under (x, z): its height and its normal's y (rays from 4 m over the expected height)
fn boden(s: &Spiel, x: f64, z: f64, um: f64) -> Option<(f64, f64)> {
    let f = Filter::mask(EBENE_WELT);
    s.sim.world().ray_cast(Vec3::new(x, um + 4.0, z), Vec3::new(0.0, -1.0, 0.0), 8.0, &f).map(|(_, h)| (h.point.y, h.normal.y))
}

/// is the stretch from a along d flat (one height, the normal up) within `halb` metres beside it, and free (no hit along it at
/// the heights) -> its floor's height
fn frei(s: &Spiel, a: Vec3, d: Vec3, laenge: f64, halb: f64, hoehen: &[f64]) -> Option<f64> {
    let (h0, n0) = boden(s, a.x, a.z, a.y)?;
    if n0 < 0.99999 {
        return None;
    }
    let quer = Vec3::new(-d.z, 0.0, d.x);
    let schritte = (laenge / 0.2) as usize;
    for k in 0..=schritte {
        let p = a + d * (laenge * k as f64 / schritte as f64);
        for q in [-halb, 0.0, halb] {
            let r = p + quer * q;
            let (h, n) = boden(s, r.x, r.z, h0)?;
            if (h - h0).abs() > 1e-4 || n < 0.99999 {
                return None;
            }
        }
    }
    // ((the obstacles on every layer: the people at the stop and the car as well as the world)
    let f = Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_LEUTE | EBENE_AUTO);
    for &y in hoehen {
        for q in [-halb, 0.0, halb] {
            let o = a + quer * q + Vec3::new(0.0, h0 + y - a.y, 0.0);
            if s.sim.world().ray_cast(o, d, laenge, &f).is_some() || s.sim.world().ray_cast(o + d * laenge, d * -1.0, laenge, &f).is_some() {
                return None;
            }
        }
    }
    // the corridor as a box from 3 cm over the floor up to the highest height: nothing in it (d runs along x or z)
    let oben = hoehen.iter().copied().fold(0.0, f64::max);
    let hh = 0.5 * (oben - 0.03);
    let half = if d.x.abs() > d.z.abs() { Vec3::new(0.5 * laenge, hh, halb) } else { Vec3::new(halb, hh, 0.5 * laenge) };
    let mitte = a + d * (0.5 * laenge);
    let mut drin = Vec::new();
    s.sim.world().overlap(&Shape::Box { half }, &Iso::new(Vec3::new(mitte.x, h0 + 0.03 + hh, mitte.z), Quat::IDENTITY), &f, &mut drin);
    if !drin.is_empty() {
        return None;
    }
    Some(h0)
}

/// the stretches across the borders of the cells in [x0, z0, x1, z1], `n` at most, spread over the border lines: `laenge` long,
/// `halb` wide on each side, free at `hoehen` over the floor; the border in the middle
fn strecken(s: &Spiel, bereich: [f64; 4], zelle: f64, laenge: f64, halb: f64, hoehen: &[f64], n: usize) -> Vec<Strecke> {
    let [x0, z0, x1, z1] = bereich;
    let mut linien: Vec<(bool, f64)> = Vec::new();
    let mut k = (x0 / zelle) as i64 - 1;
    while (k as f64) * zelle < x1 {
        let x = k as f64 * zelle;
        if x > x0 + laenge / 2.0 && x < x1 - laenge / 2.0 {
            linien.push((true, x));
        }
        k += 1;
    }
    let mut k = (z0 / zelle) as i64 - 1;
    while (k as f64) * zelle < z1 {
        let z = k as f64 * zelle;
        if z > z0 + laenge / 2.0 && z < z1 - laenge / 2.0 {
            linien.push((false, z));
        }
        k += 1;
    }
    let mut out = Vec::new();
    // each line in turn, a stretch every 1.5 m along it (both ways across), until n
    let mut gefunden: Vec<Vec<Strecke>> = Vec::new();
    for &(senkrecht, w) in &linien {
        let mut v = Vec::new();
        let (lo, hi) = if senkrecht { (z0, z1) } else { (x0, x1) };
        let mut t = lo + 2.0;
        while t < hi - 2.0 && v.len() < n {
            // (not along another border line: within a metre of one the stretch runs over a corner of four cells)
            let k = anim::floor(t / zelle + 0.5);
            if (t - k * zelle).abs() < 1.0 {
                t += 1.5;
                continue;
            }
            let (a, d) = if senkrecht { (Vec3::new(w - laenge / 2.0, 0.0, t), Vec3::new(1.0, 0.0, 0.0)) } else { (Vec3::new(t, 0.0, w - laenge / 2.0), Vec3::new(0.0, 0.0, 1.0)) };
            if let Some(h) = frei(s, a, d, laenge, halb, hoehen) {
                v.push(Strecke { a: Vec3::new(a.x, h, a.z), d, laenge, hoehe: h, grenze: laenge / 2.0 });
                // (the next one at least 6 m along the line)
                t += 6.0;
            }
            t += 1.5;
        }
        gefunden.push(v);
    }
    let mut runde = 0;
    while out.len() < n && gefunden.iter().any(|v| v.len() > runde) {
        for v in &gefunden {
            if out.len() < n {
                if let Some(x) = v.get(runde) {
                    out.push(*x);
                }
            }
        }
        runde += 1;
    }
    out
}

/// what a crossing measured near the border
#[derive(Clone, Copy, Debug, Default)]
struct Messung {
    ticks: u32,
    am_boden: bool,
    hoehe: f64,
    neigung: f64,
    tempo: f64,
    quer: f64,
    /// the feet's steady height over the floor
    ueber: f64,
}

/// the figure along a stretch from a standstill (walking or running) -> near the border: always on the ground, the largest
/// height off its steady height on the stretch, the largest angle of its ground's normal (degrees), the lowest speed against its steady speed, the
/// largest distance from the line
fn gehen(s: &mut Spiel, st: &Strecke, laufen: bool) -> Messung {
    s.modus = Modus::ZuFuss;
    s.figur = CharacterState::new(st.a + Vec3::new(0.0, 0.002, 0.0));
    let soll = physics::math::atan2(-st.d.x, -st.d.z);
    let mut wege: Vec<(f64, Vec3, bool, f64, f64)> = Vec::new();
    let mut vorher = s.figur.position;
    for _ in 0..(60.0 * (st.laenge + 2.0) / if laufen { 4.0 } else { 1.3 }) as usize {
        s.kamera.yaw = soll;
        let e = Eingabe { vor: 1.0, laufen, ..Eingabe::default() };
        s.tick(&e);
        let p = s.figur.position;
        let along = (p - st.a).dot(st.d);
        let v = (p - vorher) * 60.0;
        vorher = p;
        let n = s.figur.ground_normal;
        wege.push((along, p, s.figur.grounded, physics::math::sqrt(v.x * v.x + v.z * v.z), physics::math::atan2(physics::math::sqrt(n.x * n.x + n.z * n.z), n.y) * 180.0 / core::f64::consts::PI));
        if along > st.laenge - 1.0 {
            break;
        }
    }
    // the steady speed: the median from 3 m on
    let mut v: Vec<f64> = wege.iter().filter(|w| w.0 > 3.0 && w.0 < st.laenge - 2.0).map(|w| w.3).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    let stetig = v.get(v.len() / 2).copied().unwrap_or(0.0);
    // the feet's steady height (the controller keeps them a little over the floor: its skin)
    let mut y: Vec<f64> = wege.iter().filter(|w| w.0 > 3.0 && w.0 < st.laenge - 2.0).map(|w| w.1.y).collect();
    y.sort_by(|a, b| a.total_cmp(b));
    let y0 = y.get(y.len() / 2).copied().unwrap_or(st.hoehe);
    let quer = Vec3::new(-st.d.z, 0.0, st.d.x);
    let mut m = Messung { am_boden: true, tempo: f64::INFINITY, ..Messung::default() };
    for w in wege.iter().filter(|w| (w.0 - st.grenze).abs() <= 2.0) {
        m.ticks += 1;
        m.am_boden &= w.2;
        m.hoehe = m.hoehe.max((w.1.y - y0).abs());
        m.neigung = m.neigung.max(w.4);
        m.tempo = m.tempo.min(if stetig > 0.0 { w.3 / stetig } else { 0.0 });
        m.quer = m.quer.max((w.1 - st.a).dot(quer).abs());
    }
    if m.ticks == 0 {
        m.am_boden = false;
        m.tempo = 0.0;
    }
    m.ueber = y0 - st.hoehe;
    m
}

/// the car along a stretch at full throttle from 20 m before the border -> near the border (6 m either side): the largest
/// loss of speed in a tick (m/s), the chassis' height and pitch against the stretch before it (mm, degrees), the speed at the
/// border
fn fahren(s: &mut Spiel, st: &Strecke) -> (f64, f64, f64, f64, u32) {
    // the car where the stretch starts, along it (the chassis looks along -z: its yaw turns -z onto d), standing; the figure in
    let gier = physics::math::atan2(-st.d.x, -st.d.z);
    let lage = game2_core::spiel::auto_iso(st.a + Vec3::new(0.0, 0.05, 0.0), gier);
    s.sim.set_iso(s.wagen.koerper, lage);
    s.sim.set_velocity(s.wagen.koerper, Vec3::ZERO, Vec3::ZERO);
    s.benutzen("auto");
    let mut proben: Vec<(f64, f64, f64, f64)> = Vec::new();
    let mut t = 0u32;
    while t < 60 * 30 {
        // (steer back onto the line: the yaw's error and the distance beside it)
        let l = s.auto_lage();
        let p = l.pos;
        let along = (p - st.a).dot(st.d);
        let quer = (p - st.a).dot(Vec3::new(-st.d.z, 0.0, st.d.x));
        let g = game2_core::spiel::gier_von_iso(&l);
        let fehler = game::camera::wrap_angle(g - gier);
        // (seite > 0 steers right; a yaw above the line's has turned left, a place beside it on the right needs left)
        let e = Eingabe { vor: 1.0, seite: (fehler * 1.0 - quer * 0.15).clamp(-1.0, 1.0), ..Eingabe::default() };
        s.tick(&e);
        t += 1;
        let l = s.auto_lage();
        let fwd = l.rot.rotate(Vec3::new(0.0, 0.0, -1.0));
        let pitch = physics::math::atan2(fwd.y, physics::math::sqrt(fwd.x * fwd.x + fwd.z * fwd.z)) * 180.0 / core::f64::consts::PI;
        proben.push(((l.pos - st.a).dot(st.d), s.auto_tempo(), l.pos.y, pitch));
        if along > st.laenge - 3.0 {
            break;
        }
    }
    let _ = s.aussteigen();
    s.modus = Modus::ZuFuss;
    // the stretch before the border (from 10 to 4 m before it) as the reference of height and pitch
    let vor: Vec<&(f64, f64, f64, f64)> = proben.iter().filter(|p| p.0 > st.grenze - 10.0 && p.0 < st.grenze - 6.0).collect();
    let (hy, hp) = if vor.is_empty() { (0.0, 0.0) } else { (vor.iter().map(|p| p.2).sum::<f64>() / vor.len() as f64, vor.iter().map(|p| p.3).sum::<f64>() / vor.len() as f64) };
    let (mut verlust, mut dy, mut dp, mut v_grenze, mut n) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0u32);
    for w in proben.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (b.0 - st.grenze).abs() > 6.0 {
            continue;
        }
        n += 1;
        verlust = verlust.max(a.1 - b.1);
        dy = dy.max((b.2 - hy).abs());
        dp = dp.max((b.3 - hp).abs());
        if a.0 <= st.grenze && b.0 > st.grenze {
            v_grenze = b.1;
        }
    }
    (verlust, dy * 1000.0, dp, v_grenze, n)
}

/// a crate sliding without friction along a stretch from 3 m before the border at 3 m/s -> within 1 m of the border: the
/// largest vertical speed (m/s), the largest angular speed (rad/s), the lowest speed against the start's, the ticks there
fn rutschen(s: &mut Spiel, st: &Strecke) -> (f64, f64, f64, u32) {
    let half = Vec3::new(0.3, 0.15, 0.3);
    let start = st.a + st.d * (st.grenze - 3.0) + Vec3::new(0.0, half.y + 0.001, 0.0);
    let Ok(id) = s.sim.add(RigidBody::dynamic(Shape::cuboid(half), Iso::at(start)).with_friction(0.0).with_restitution(0.0).with_velocity(st.d * 3.0).with_layers(EBENE_LEUTE, EBENE_WELT)) else {
        return (f64::INFINITY, f64::INFINITY, 0.0, 0);
    };
    let (mut vy, mut w, mut tempo, mut n) = (0.0f64, 0.0f64, f64::INFINITY, 0u32);
    for _ in 0..(60.0 * 5.0 / 3.0) as usize {
        s.sim.step(1.0 / 60.0);
        let (Some(iso), Some((v, om))) = (s.sim.iso(id), s.sim.velocity(id)) else { break };
        let along = (iso.pos - st.a).dot(st.d);
        if (along - st.grenze).abs() <= 1.0 {
            n += 1;
            vy = vy.max(v.y.abs());
            w = w.max(om.length());
            tempo = tempo.min(v.dot(st.d) / 3.0);
        }
        if along > st.grenze + 1.5 {
            break;
        }
    }
    s.sim.remove(id);
    (vy, w, if n == 0 { 0.0 } else { tempo }, n)
}

pub fn run(c: &mut Ctx) {
    let Some(dir) = crate::welt::ordner() else {
        c.skip("keine gebackene Welt (python apps/game2/tools/welt.py)");
        return;
    };
    let w = match crate::welt::Welt::laden(&dir) {
        Ok(w) => w,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let mut s = match crate::t_spiel::welt_spiel(&w) {
        Ok((s, _)) => s,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let bereich = s.orte.grenze;
    let zelle = w.pack.cell_size;
    // the figure: 24 m, 40 cm either side free at knee, hip and head height
    let zu_fuss = strecken(&s, bereich, zelle, 24.0, 0.4, &[0.3, 1.0, 1.75], 8);
    c.check(zu_fuss.len() >= 2, || format!("nur {} Strecken über eine Grenze für die Figur gefunden", zu_fuss.len()));
    for st in &zu_fuss {
        for laufen in [false, true] {
            let m = gehen(&mut s, st, laufen);
            let wo = format!("{} bei {:.1}, {:.1} nach {:.0}, {:.0}", if laufen { "laufen" } else { "gehen" }, st.a.x + st.d.x * st.grenze, st.a.z + st.d.z * st.grenze, st.d.x, st.d.z);
            c.note(&format!("{wo}: {} Takte an der Grenze, am Boden {}, die Füße {:.2} mm über dem Boden und bis {:.2} mm anders, Neigung des Bodens bis {:.3} Grad, Tempo mindestens {:.3} des steten, bis {:.3} m neben der Linie",
                m.ticks, m.am_boden, m.ueber * 1000.0, m.hoehe * 1000.0, m.neigung, m.tempo, m.quer));
            c.check(m.ticks > 0 && m.am_boden, || format!("{wo}: die Figur verlor an der Grenze den Boden"));
            c.check(m.hoehe <= 0.003, || format!("{wo}: die Füße an der Grenze {:.1} mm höher oder tiefer als auf der Strecke", m.hoehe * 1000.0));
            c.check(m.neigung <= 1.0, || format!("{wo}: der Boden {:.2} Grad geneigt (eine aktive Kante?)", m.neigung));
            c.check(m.tempo >= 0.97, || format!("{wo}: die Figur blieb hängen: {:.1} % ihres Tempos", m.tempo * 100.0));
            c.check(m.quer <= 0.03, || format!("{wo}: {:.3} m neben der Linie geschoben", m.quer));
        }
    }
    // a crate sliding over each of the figure's stretches
    for st in &zu_fuss {
        let (vy, w, tempo, n) = rutschen(&mut s, st);
        let wo = format!("rutschen bei {:.1}, {:.1} nach {:.0}, {:.0}", st.a.x + st.d.x * st.grenze, st.a.z + st.d.z * st.grenze, st.d.x, st.d.z);
        c.note(&format!("{wo}: {n} Takte an der Grenze, senkrecht bis {vy:.4} m/s, Drehung bis {w:.4} rad/s, Tempo mindestens {tempo:.4} des Anfangs"));
        c.check(n > 0 && vy <= 0.1 && w <= 1.0 && tempo >= 0.99, || format!("{wo}: die Kiste stieß an der Grenze an ({vy:.3} m/s senkrecht, {w:.3} rad/s, {:.1} % ihres Tempos)", tempo * 100.0));
    }
    // the car: 60 m, 1.3 m either side free up to 2.2 m
    let gefahren = strecken(&s, bereich, zelle, 60.0, 1.3, &[0.15, 0.8, 1.6, 2.2], 3);
    if gefahren.is_empty() {
        c.note("keine freie, ebene Strecke von 60 m über eine Grenze für den Wagen");
    }
    for st in &gefahren {
        let (verlust, dy, dp, v, n) = fahren(&mut s, st);
        let wo = format!("fahren bei {:.1}, {:.1} nach {:.0}, {:.0}", st.a.x + st.d.x * st.grenze, st.a.z + st.d.z * st.grenze, st.d.x, st.d.z);
        c.note(&format!("{wo}: {n} Takte an der Grenze, an ihr {v:.1} m/s, Tempo verloren bis {verlust:.4} m/s je Takt, das Fahrgestell bis {dy:.2} mm und {dp:.3} Grad anders als davor"));
        c.check(n > 0 && v > 3.0, || format!("{wo}: der Wagen kam mit {v:.1} m/s an der Grenze an"));
        c.check(verlust <= 0.005, || format!("{wo}: der Wagen verlor {verlust:.3} m/s in einem Takt"));
        c.check(dy <= 3.0 && dp <= 0.2, || format!("{wo}: das Fahrgestell {dy:.1} mm und {dp:.2} Grad anders als davor"));
    }
}
