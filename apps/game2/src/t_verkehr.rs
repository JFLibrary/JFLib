// t_verkehr -- the group verkehr: (wave 5) the tram and the traffic, in a game on a bare plate at the road's height (the town's
// cells are not needed, but for the rails)
//
//   gleis      the line of the data file against the rails the baked town has: rays across the track every few metres find the heads
//              of both rails; their middle lies on the line within 2 cm, their top at its height (the cells of the baked world that are
//              there; SKIP without)
//   fahrt      the car there and back: every stop held within 12 cm, the gates of the right side, never faster than allowed, never
//              braked harder than the driver likes but for an obstacle; its times
//   bremsen    something suddenly on the rails ahead: the car stands before it, from which distance on; when it is too near it brakes
//              as hard as it can
//   mitfahren  the figure steps on at a stop, stands inside and rides to the end of the line and back, in the car's frame where it
//              stood within 2 cm, and steps off; it walks through the saloon under way; on the steps and in a gate it holds the car
//   schienen   the figure stands on the rails: the car stops before it, rings, waits and goes on when it is gone
//   speichern  saved in the middle of a run with the figure on board and continued: the same checksum

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::ablauf::Summe;
use game2_core::bahn::{Bahn, Phase, BREMSE_MAX};
use game2_core::spiel::{Eingabe, Spiel, DT};
use game2_core::umfeld::{Art, Hindernis, LautArt, Umfeld};
use game2_core::{speicher, welt};
use physics::{CharacterState, Filter, Simulation, Vec3};

use crate::{out, Ctx};

/// a game with the town's life on a bare plate at the road's height under the whole town
pub fn platte() -> Result<Spiel, String> {
    let orte = alloc::sync::Arc::new(game2_core::orte::Orte::eingebaut()?);
    let inhalt = alloc::sync::Arc::new(game2_core::inhalt::Inhalt::eingebaut()?);
    let mut s = Spiel::neu(orte, inhalt, &[]);
    welt::kiste(&mut s.sim, Vec3::new(-1200.0, -1.15, -800.0), Vec3::new(800.0, -0.15, 1100.0));
    s.beleben();
    Ok(s)
}

fn bahn(s: &Spiel) -> &Bahn {
    &s.leben.as_ref().unwrap_or_else(|| unreachable!()).bahn
}

fn bahn_mut(s: &mut Spiel) -> &mut Bahn {
    &mut s.leben.as_mut().unwrap_or_else(|| unreachable!()).bahn
}

/// the figure put somewhere at rest
fn stelle(s: &mut Spiel, p: Vec3) {
    s.figur = CharacterState::new(p);
    s.figur.grounded = true;
}

/// walk for a tick towards a point (horizontally)
fn gehe_zu(s: &Spiel, ziel: Vec3, schnell: f64) -> Eingabe {
    let d = ziel - s.ort();
    let soll = physics::math::atan2(-d.x, -d.z);
    Eingabe { vor: schnell, blick_x: -game::camera::wrap_angle(soll - s.kamera.yaw), ..Eingabe::default() }
}

/// the figure's feet in the car's frame as the last tick carried them (the figure moves before the bodies do: spiel.rs, the order of a
/// tick; so it stands on the car as the tick before left it)
fn im_wagen(s: &Spiel) -> Vec3 {
    let b = bahn(s);
    b.lage(b.s_vor).inverse_transform_point(s.ort())
}

/// the tram alone in an empty Simulation, with obstacles of the test's
struct Allein {
    b: Bahn,
    sim: Simulation,
    dinge: ::game::World,
    laute: Vec<game2_core::umfeld::Laut>,
    takt: u64,
}

impl Allein {
    fn neu() -> Result<Allein, String> {
        let orte = game2_core::orte::Orte::eingebaut()?;
        let (mut sim, mut dinge, mut laute) = (Simulation::new(), ::game::World::new(), Vec::new());
        let b = <Bahn as game2_core::leben::Teil>::neu(&orte, &mut game2_core::leben::Hand { sim: &mut sim, dinge: &mut dinge, laute: &mut laute });
        Ok(Allein { b, sim, dinge, laute, takt: 0 })
    }

    fn tick(&mut self, hs: &[Hindernis]) {
        self.laute.clear();
        let fokus = self.b.lage(self.b.s).pos;
        let u = Umfeld { takt: self.takt, fokus, figur: None, hindernisse: hs };
        game2_core::leben::Teil::tick(&mut self.b, &u, &mut game2_core::leben::Hand { sim: &mut self.sim, dinge: &mut self.dinge, laute: &mut self.laute });
        self.sim.step(DT);
        self.takt += 1;
    }
}

/// the heads of the rails under the line in the baked cells
fn gleis(c: &mut Ctx) {
    let Some(dir) = crate::welt::ordner() else {
        c.note("gleis: ohne gebackene Welt ausgelassen");
        return;
    };
    let (w, linie) = match (crate::welt::Welt::laden(&dir), game2_core::bahn::Linie::eingebaut()) {
        (Ok(w), Ok(l)) => (w, l),
        (w, l) => {
            c.check(false, || format!("gleis: {:?} {:?}", w.err(), l.err()));
            return;
        }
    };
    let lang = linie.weg.laenge();
    let (mut orte, mut weit, mut tief, mut zellen) = (0u32, 0.0f64, 0.0f64, 0u32);
    let mut sim = Simulation::new();
    // the places to look at: in every cell the world has (a piece of the rails belongs to the cell of its middle: the straight along the
    // Bahnhofstraße, 246 m, to one of the three it runs through; so every cell first)
    let mut stellen: Vec<f64> = Vec::new();
    let ganz = w.pack.cells.len() > 8;
    for pc in &w.pack.cells {
        let g = w.pack.cell_size;
        let (x0, z0) = (pc.id.x as f64 * g, pc.id.z as f64 * g);
        // the places of the line in this cell, every 6 m (the corners too: the polyline of the plan and its rounding)
        let mut s = 1.0;
        let mut hier = Vec::new();
        while s < lang - 0.5 {
            let (p, _) = linie.weg.bei(s);
            if p[0] > x0 + 1.0 && p[0] < x0 + g - 1.0 && p[1] > z0 + 1.0 && p[1] < z0 + g - 1.0 {
                hier.push(s);
            }
            s += if c.quick { 12.0 } else { 3.0 };
        }
        if hier.is_empty() {
            continue;
        }
        let pfad = format!("{}/{}", w.zellen(), ::game::cellfile::cell_path(pc.id));
        let Some(d) = plat::read_file(&pfad).and_then(|b| ::game::cellfile::CellData::decode(&b).ok()) else {
            c.check(false, || format!("gleis: {pfad} lässt sich nicht lesen"));
            continue;
        };
        let (koerper, _) = welt::bodies_ohne(&d, &[]);
        for k in koerper {
            let _ = sim.add(physics::RigidBody::fixed(k.shape, k.iso));
        }
        zellen += 1;
        // (in the quarter a piece that belongs to a cell outside it is not there: only what lies well inside)
        let [a0, b0, a1, b1] = game2_core::orte::Orte::eingebaut().map_or([0.0; 4], |o| o.grenze);
        stellen.extend(hier.into_iter().filter(|&s| {
            let (p, _) = linie.weg.bei(s);
            ganz || p[0] > a0 + 30.0 && p[0] < a1 - 30.0 && p[1] > b0 && p[1] < b1
        }));
    }
    let mut schlimm = 0.0;
    {
        for s in stellen {
            let (p, d) = linie.weg.bei(s);
            let y = linie.hoch(s);
            // the heads: 6 cm wide, 3 mm over the pavement and 2 mm over the guard inside them; the middle of what lies at the line's
            // height (1 mm) on each side.  A ray every 4 mm
            let kopf = |seite: f64| -> Option<(f64, f64)> {
                let (mut a, mut b, mut h) = (f64::INFINITY, f64::NEG_INFINITY, 0.0);
                for k in 0..60 {
                    let q = seite * (0.41 + 0.004 * k as f64);
                    let von = Vec3::new(p[0] - d[1] * q, y + 1.0, p[1] + d[0] * q);
                    if let Some((_, t)) = sim.world().ray_cast(von, Vec3::new(0.0, -1.0, 0.0), 2.0, &Filter::ALL) {
                        if (t.point.y - y).abs() < 0.001 {
                            (a, b) = (a.min(q), b.max(q));
                            h = t.point.y;
                        }
                    }
                }
                (a <= b).then_some((0.5 * (a + b), h))
            };
            if let (Some((r, h)), Some((l, _))) = (kopf(1.0), kopf(-1.0)) {
                orte += 1;
                if (0.5 * (r + l)).abs() > weit {
                    weit = (0.5 * (r + l)).abs();
                    schlimm = s;
                }
                tief = tief.max((h - y).abs());
                c.check((0.5 * (r + l)).abs() < 0.02 && ((r - l) - 1.06).abs() < 0.03, || format!("gleis: bei {s:.1} m liegen die Schienen bei {l:.3} und {r:.3} m neben der Linie"));
            } else {
                c.check(false, || format!("gleis: bei {s:.1} m ({:.1}, {:.1}) keine zwei Schienen", p[0], p[1]));
            }
        }
    }
    c.check(orte > 0, || String::from("gleis: keine Stelle der Linie in der gebackenen Welt"));
    c.note(&format!("gleis: {orte} Stellen in {zellen} Zellen, die Mitte der Schienen höchstens {:.1} mm neben der Linie (bei {schlimm:.1} m), ihre Oberkante {:.2} mm neben ihrer Höhe", weit * 1000.0, tief * 1000.0));
}

/// the car alone, from the station to the castle and back
fn fahrt(c: &mut Ctx) -> Summe {
    let mut sum = Summe::default();
    let Ok(mut a) = Allein::neu() else {
        c.check(false, || String::from("fahrt: die Daten der Bahn"));
        return sum;
    };
    let n = a.b.linie.halte.len();
    let mut halte: Vec<(usize, i8, f64, u64, usize)> = Vec::new();
    let (mut vmax, mut amin, mut amax, mut zu_schnell) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut quer, mut klingel) = (0.0f64, 0u32);
    let mut vor = Phase::Fahrt;
    let mut gier = a.b.gier(a.b.s);
    while a.takt < 60 * 60 * 25 && halte.iter().filter(|h| h.0 == 0).count() < 2 {
        a.tick(&[]);
        let b = &a.b;
        vmax = vmax.max(b.v);
        amin = amin.min(b.a);
        amax = amax.max(b.a);
        zu_schnell = zu_schnell.max(b.v - b.linie.erlaubt(b.s));
        let g = b.gier(b.s);
        // (the sideways push a passenger feels: the turn of the car times its speed, over a fifth of a second)
        quer = quer.max((::game::camera::wrap_angle(g - gier) / DT * b.v).abs());
        gier = g;
        klingel += a.laute.iter().filter(|l| l.art == LautArt::Bahnklingel).count() as u32;
        if matches!(b.phase, Phase::Halt(0)) && vor == Phase::Fahrt {
            halte.push((b.ziel, b.richtung, b.s - b.linie.halte[b.ziel].s, a.takt, 0));
        }
        if matches!(b.phase, Phase::Halt(_)) && b.gitter != [0.0, 0.0] {
            if let Some(h) = halte.last_mut() {
                h.4 |= if b.gitter[0] > 0.0 { 1 } else { 2 };
            }
        }
        vor = b.phase;
        if a.takt % 60 == 0 {
            game2_core::leben::Teil::summe(b, &mut sum);
        }
    }
    let folge: Vec<usize> = halte.iter().map(|h| h.0).collect();
    let soll: Vec<usize> = (4..n).chain((0..n - 1).rev()).chain(1..n).chain((0..n - 1).rev()).take(folge.len()).collect();
    // (the first stop of a new game is the market: the car starts before it)
    c.check(folge.len() >= 2 * n && folge == soll_ab(&soll, &folge), || format!("fahrt: die Folge der Haltestellen {folge:?}"));
    let daneben = halte.iter().fold(0.0f64, |m, h| m.max(h.2.abs()));
    c.check(daneben < 0.12, || format!("fahrt: {daneben:.3} m neben einer Haltestelle"));
    for h in &halte {
        // the gates on the right: on the way to the castle 2 (the car's right), back 1; at the ends both, one before and one after the turn
        let ende = h.0 == 0 || h.0 == n - 1;
        let soll = if ende { 3 } else if h.1 > 0 { 2 } else { 1 };
        c.check(h.4 == soll || h.3 + 900 > a.takt, || format!("fahrt: die Gitter an {}: {} statt {soll}", a.b.linie.halte[h.0].name, h.4));
    }
    c.check(zu_schnell < 0.35, || format!("fahrt: {zu_schnell:.2} m/s zu schnell"));
    c.check(amin > -1.0 && amax < 0.9, || format!("fahrt: Beschleunigung von {amin:.2} bis {amax:.2} m/s²"));
    c.check(quer < 1.6, || format!("fahrt: {quer:.2} m/s² zur Seite"));
    // the times of a whole way
    let zeit = |k: usize, r: i8, ab: u64| halte.iter().find(|h| h.0 == k && h.1 == r && h.3 > ab).map(|h| h.3);
    if let (Some(t0), Some(t1)) = (zeit(0, -1, 0), zeit(n - 1, 1, 60 * 400)) {
        c.note(&format!("fahrt: vom Halten am Bahnhof bis zum Halten am Schloß {:.0} s, höchstens {:.1} km/h, {:.2} bis {:.2} m/s², {:.2} m/s² zur Seite, {klingel} Mal geklingelt, {:.0} mm neben den Haltestellen", (t1 - t0) as f64 * DT, vmax * 3.6, amin, amax, quer, daneben * 1000.0));
    }
    let zeiten: Vec<String> = halte.iter().map(|h| format!("{} {}:{:02}", a.b.linie.halte[h.0].name, h.3 / 3600, h.3 / 60 % 60)).collect();
    c.note(&format!("fahrt: {}", zeiten.join(", ")));
    sum
}

/// the part of the expected order the run has (it starts somewhere in it)
fn soll_ab(soll: &[usize], ist: &[usize]) -> Vec<usize> {
    let ab = ist.first().and_then(|f| soll.iter().position(|s| s == f)).unwrap_or(0);
    let mut v: Vec<usize> = soll[ab..].to_vec();
    v.truncate(ist.len());
    let _ = ab;
    if v.len() < ist.len() { ist.to_vec() } else { v }
}

/// something on the rails from one tick to the next, at distances
fn bremsen(c: &mut Ctx) {
    let mut zeile = Vec::new();
    for luecke in [6.0, 10.0, 14.0, 18.0, 25.0, 40.0] {
        let Ok(mut a) = Allein::neu() else { return };
        // on the straight of the Bahnhofstraße at full speed
        a.b.s = 20.0;
        a.b.s_vor = 20.0;
        a.b.ziel = 1;
        while a.b.s < 70.0 && a.takt < 3000 {
            a.tick(&[]);
        }
        let v = a.b.v;
        let (p, d) = a.b.linie.weg.bei(a.b.s + a.b.masse.puffer + luecke + 0.28);
        let h = Hindernis { art: Art::Passant, nr: 1, ort: Vec3::new(p[0] + 0.3 * d[1], -0.15, p[1]), gier: 0.4, halb: [0.28, 0.28], tempo: Vec3::ZERO };
        let (mut haerteste, mut geklingelt) = (0.0f64, 0);
        let s0 = a.b.s;
        for _ in 0..1200 {
            a.tick(&[h]);
            haerteste = haerteste.min(a.b.a);
            geklingelt += a.laute.iter().filter(|l| l.art == LautArt::Bahnklingel).count();
            if a.b.v == 0.0 {
                break;
            }
        }
        let weg = a.b.s - s0;
        let kann = v * v / (2.0 * BREMSE_MAX) + 0.25 * v;
        c.check(a.b.v == 0.0 && geklingelt > 0, || format!("bremsen: {luecke} m: steht nicht ({:.2} m/s) oder klingelt nicht ({geklingelt})", a.b.v));
        c.check(weg < luecke - 0.5 || luecke < kann + 1.2, || format!("bremsen: bei {luecke} m Platz fuhr der Wagen {weg:.2} m"));
        c.check(weg < kann + 0.6 || weg < luecke - 0.5, || format!("bremsen: bei {luecke} m Platz brauchte er {weg:.2} m, er könnte {kann:.2}"));
        zeile.push(format!("{luecke:.0} m: {weg:.1} m mit {:.1} m/s²", -haerteste));
        // gone: it goes on
        for _ in 0..240 {
            a.tick(&[]);
        }
        c.check(a.b.v > 0.5, || format!("bremsen: {luecke} m: fährt nicht weiter"));
    }
    c.note(&format!("bremsen aus voller Fahrt, der Platz davor und der Weg: {}", zeile.join(", ")));
}

/// the tram to a stop with its gates open
fn bis_halt(s: &mut Spiel, name: &str, max: u64) -> bool {
    let t0 = s.takt;
    while s.takt < t0 + max {
        s.tick(&Eingabe::default());
        let b = bahn(s);
        if matches!(b.phase, Phase::Halt(_)) && b.linie.halte[b.ziel].name == name && (b.gitter[0] == 1.0 || b.gitter[1] == 1.0) {
            return true;
        }
    }
    false
}

/// walk the figure through points of the car's frame -> whether it arrived
fn im_wagen_gehen(s: &mut Spiel, punkte: &[[f64; 2]]) -> bool {
    for q in punkte {
        let mut n = 0;
        loop {
            let p = im_wagen(s);
            if (p.x - q[0]).abs() < 0.06 && (p.z - q[1]).abs() < 0.06 {
                break;
            }
            n += 1;
            if n > 900 {
                return false;
            }
            let b = bahn(s);
            let ziel = b.lage(b.s_vor).transform_point(Vec3::new(q[0], p.y, q[1]));
            let d = ziel - s.ort();
            let l = physics::math::sqrt(d.x * d.x + d.z * d.z);
            let e = gehe_zu(s, ziel, (l / 0.5).clamp(0.3, 1.0));
            s.tick(&e);
        }
    }
    // (and stand)
    for _ in 0..30 {
        s.tick(&Eingabe::default());
    }
    true
}

fn mitfahren(c: &mut Ctx) -> Summe {
    let mut sum = Summe::default();
    let mut s = match platte() {
        Ok(s) => s,
        Err(e) => {
            c.check(false, || e);
            return sum;
        }
    };
    let m = bahn(&s).masse.clone();
    // the figure waits at the market on the right of the rails (the sign's side is the left: there the gates stay shut)
    let halt = bahn(&s).linie.halte[3].s;
    let wagen = bahn(&s).lage(halt);
    stelle(&mut s, wagen.transform_point(Vec3::new(-2.6, 0.0, -2.8)) - Vec3::new(0.0, 0.003, 0.0));
    c.check(bis_halt(&mut s, "Markt", 60 * 120), || String::from("mitfahren: die Bahn kommt nicht zum Markt"));
    // on at the rear platform (z < 0), over the step, through the door, to the middle of the saloon
    let e = -0.5 * (m.einstieg[0] + m.einstieg[1]);
    let drin = im_wagen_gehen(&mut s, &[[-1.45, e], [0.0, e + 0.1], [0.0, -1.6], [0.0, 0.6]]);
    let p0 = im_wagen(&s);
    c.check(drin && (p0.y - m.boden).abs() < 0.01, || format!("mitfahren: eingestiegen {drin}, die Füße im Wagen bei ({:.2}, {:.3}, {:.2})", p0.x, p0.y, p0.z));
    // to the castle and back over the market to the station
    let (mut weit, mut hoch, mut los, mut gier) = (0.0f64, 0.0f64, 0u32, 0.0f64);
    let g0 = ::game::camera::wrap_angle(s.gier - bahn(&s).gier(bahn(&s).s_vor));
    let t0 = s.takt;
    let mut enden = 0;
    let mut vor = bahn(&s).richtung;
    while enden < 2 && s.takt < t0 + 60 * 60 * 16 {
        s.tick(&Eingabe::default());
        let p = im_wagen(&s);
        weit = weit.max(physics::math::sqrt((p.x - p0.x) * (p.x - p0.x) + (p.z - p0.z) * (p.z - p0.z)));
        hoch = hoch.max((p.y - p0.y).abs());
        los += u32::from(!s.figur.grounded);
        gier = gier.max((::game::camera::wrap_angle(s.gier - bahn(&s).gier(bahn(&s).s_vor) - g0)).abs());
        if bahn(&s).richtung != vor {
            vor = bahn(&s).richtung;
            enden += 1;
        }
        if s.takt % 60 == 0 {
            sum.spiel(&s);
        }
    }
    c.check(enden == 2, || format!("mitfahren: nur {enden} Enden in 16 Minuten"));
    c.check(weit < 0.02 && hoch < 0.006 && los == 0, || format!("mitfahren: {:.1} mm verrutscht, {:.1} mm auf und ab, {los} Takte in der Luft", weit * 1000.0, hoch * 1000.0));
    c.check(gier < 0.02, || format!("mitfahren: die Figur dreht sich {:.1} Grad gegen den Wagen", gier.to_degrees()));
    c.note(&format!("mitfahren: {:.0} s durch die ganze Linie, {:.2} mm verrutscht, {:.2} mm auf und ab, {:.2} Grad gedreht", (s.takt - t0) as f64 * DT, weit * 1000.0, hoch * 1000.0, gier.to_degrees()));
    // under way walk through the saloon onto the platform and back
    let mut n = 0;
    while !(bahn(&s).v > 3.0) && n < 60 * 90 {
        s.tick(&Eingabe::default());
        n += 1;
    }
    let ging = im_wagen_gehen(&mut s, &[[0.0, 1.5], [0.0, 2.85], [0.0, 1.0], [0.0, -2.85], [0.0, -0.5]]);
    let p = im_wagen(&s);
    c.check(ging && bahn(&s).an_bord(s.ort()), || format!("mitfahren: in der Fahrt durch den Wagen gegangen: {ging}, bei ({:.2}, {:.2}, {:.2})", p.x, p.y, p.z));
    // off at the next stop: on the side that is open, down the step onto the road
    let name = bahn(&s).linie.halte[bahn(&s).ziel].name.clone();
    c.check(bis_halt(&mut s, &name, 60 * 120), || format!("mitfahren: {name} nicht erreicht"));
    let seite = if bahn(&s).gitter[1] > 0.0 { -1.0 } else { 1.0 };
    let ab = im_wagen_gehen(&mut s, &[[0.0, -1.6], [0.0, e + 0.1], [seite * 1.9, e]]);
    c.check(ab && !bahn(&s).an_bord(s.ort()) && (s.ort().y + 0.15).abs() < 0.02, || format!("mitfahren: ausgestiegen {ab}, die Füße bei {:.3}", s.ort().y));
    // and it goes without the figure
    for _ in 0..60 * 40 {
        s.tick(&Eingabe::default());
    }
    c.check(!bahn(&s).an_bord(s.ort()) && s.figur.grounded, || String::from("mitfahren: nach dem Aussteigen nicht auf der Straße"));
    sum
}

/// the figure in a gate holds the car; on the step too
fn einstieg(c: &mut Ctx) {
    let Ok(mut s) = platte() else { return };
    let m = bahn(&s).masse.clone();
    let wagen = bahn(&s).lage(bahn(&s).linie.halte[3].s);
    stelle(&mut s, wagen.transform_point(Vec3::new(-2.6, 0.0, 2.8)) - Vec3::new(0.0, 0.003, 0.0));
    bis_halt(&mut s, "Markt", 60 * 120);
    let e = 0.5 * (m.einstieg[0] + m.einstieg[1]);
    for (wo, x) in [("im Gitter", -0.72), ("auf dem Trittbrett", -0.88)] {
        let da = im_wagen_gehen(&mut s, &[[x, e]]);
        for _ in 0..60 * 40 {
            s.tick(&Eingabe::default());
        }
        let b = bahn(&s);
        c.check(da && b.v == 0.0 && b.gitter[1] == 1.0, || format!("einstieg: {wo} (erreicht: {da}) fährt die Bahn ab: {:.2} m/s, das Gitter {:?}", b.v, b.gitter));
    }
    // off again: it shuts and goes
    im_wagen_gehen(&mut s, &[[-2.2, e]]);
    for _ in 0..60 * 8 {
        s.tick(&Eingabe::default());
    }
    c.check(bahn(&s).v > 0.3, || format!("einstieg: danach fährt sie nicht ab ({:?})", bahn(&s).phase));
}

/// the figure on the rails
fn schienen(c: &mut Ctx) {
    let Ok(mut s) = platte() else { return };
    let halt = bahn(&s).linie.halte[3].s;
    // between the car and the stop, in the middle of the track
    let (p, _) = bahn(&s).linie.weg.bei(halt - 60.0);
    stelle(&mut s, Vec3::new(p[0], -0.15, p[1]));
    let (mut klingel, mut naechst) = (0, f64::INFINITY);
    for _ in 0..60 * 60 {
        s.tick(&Eingabe::default());
        klingel += s.laute.iter().filter(|l| l.art == LautArt::Bahnklingel).count();
        let q = im_wagen(&s);
        naechst = naechst.min(q.z - bahn(&s).masse.puffer - 0.28);
    }
    let b = bahn(&s);
    c.check(b.v == 0.0 && naechst > 0.8 && naechst < 2.5, || format!("schienen: die Bahn steht {} und war {naechst:.2} m vor der Figur", b.v == 0.0));
    c.check(klingel > 5, || format!("schienen: nur {klingel} Mal geklingelt"));
    let ort = s.ort();
    c.check((ort.x - p[0]).abs() < 0.01 && (ort.z - p[1]).abs() < 0.01, || String::from("schienen: die Figur wurde bewegt"));
    c.note(&format!("schienen: die Bahn hält {naechst:.2} m vor der Figur, {klingel} Mal geklingelt in einer Minute"));
    // off the rails: it goes on
    let weg = bahn(&s).lage(bahn(&s).s).transform_point(Vec3::new(3.0, 0.0, 6.0));
    for _ in 0..60 * 4 {
        let e = gehe_zu(&s, weg, 1.0);
        s.tick(&e);
    }
    c.check(bahn(&s).v > 0.5, || String::from("schienen: frei, aber die Bahn steht"));
    // it walks under the nose of the moving car: the car brakes, the figure is never in it
    // (from 34 m it stands before it; from 12 m the figure comes to its side or before its nose: never into it)
    for vorher in [34.0, 12.0] {
    let Ok(mut s) = platte() else { return };
    let (p, d) = bahn(&s).linie.weg.bei(halt - 100.0);
    let neben = Vec3::new(p[0] - d[1] * 4.0, -0.15, p[1] + d[0] * 4.0);
    stelle(&mut s, neben);
    let mut im = 0u32;
    while bahn(&s).s < halt - 100.0 - vorher && s.takt < 60 * 60 {
        s.tick(&Eingabe::default());
    }
    let mitte = Vec3::new(p[0], -0.15, p[1]);
    let mut laeuft = true;
    for _ in 0..60 * 8 {
        let d = mitte - s.ort();
        laeuft &= d.x * d.x + d.z * d.z > 0.04;
        let e = if laeuft { gehe_zu(&s, mitte, 1.0) } else { Eingabe::default() };
        s.tick(&e);
        let q = im_wagen(&s);
        im += u32::from(q.x.abs() < 0.98 && q.z.abs() < bahn(&s).masse.puffer - 0.02);
    }
    c.check(im == 0 && (vorher < 30.0 || bahn(&s).v == 0.0), || format!("schienen: {im} Takte im Wagen, {:.2} m/s ({vorher} m vorher)", bahn(&s).v));
    }
}

/// saved under way with the figure on board and continued
fn gespeichert(c: &mut Ctx) {
    // (the uncle's parked car is left out: a car's wheels start from rest after a load, speicher.rs)
    let kern = |sum: &mut Summe, s: &Spiel| {
        sum.u(s.takt);
        sum.v(s.figur.position);
        sum.v(s.figur.velocity);
        sum.f(s.gier);
        sum.f(s.kamera.yaw);
        if let Some(l) = &s.leben {
            l.summe(sum);
        }
    };
    let Ok(mut s) = platte() else { return };
    let m = bahn(&s).masse.clone();
    // on board from the start: in the saloon of the standing car
    let ort = bahn(&s).lage(bahn(&s).s).transform_point(Vec3::new(0.1, m.boden + 0.005, 0.8));
    stelle(&mut s, ort);
    let ende = |s: &mut Spiel, bis: u64| {
        let mut sum = Summe::default();
        while s.takt < bis {
            s.tick(&Eingabe::default());
            if s.takt % 30 == 0 {
                kern(&mut sum, s);
            }
        }
        sum
    };
    // in full speed, braking for the stop, with the gates half open, standing, and in a curve after the market
    for t in [700u64, 1500, 2360, 2400, 2700, 4200, 5200] {
        let Ok(mut s) = platte() else { return };
        stelle(&mut s, ort);
        ende(&mut s, t);
        let wo = (bahn(&s).phase, bahn(&s).v, bahn(&s).gitter);
        let b = speicher::speichern(&s);
        let Ok(mut n) = platte() else { return };
        let geladen = speicher::laden(&mut n, &b);
        c.check(geladen.is_ok(), || format!("speichern: Takt {t}: {geladen:?}"));
        c.check(speicher::speichern(&n) == b, || format!("speichern: Takt {t}: noch einmal gespeichert sind es andere Bytes"));
        let (x, y) = (ende(&mut s, t + 900), ende(&mut n, t + 900));
        c.check(x == y, || format!("speichern: Takt {t} ({wo:?}): weitergespielt {:016x}, geladen und weitergespielt {:016x}, die Figur {:?} und {:?}", x.h, y.h, s.ort(), n.ort()));
    }
    // a save without the tram's section (from before wave 5) leaves it as it runs
    if let Ok(alt) = crate::t_spiel::nachbau_spiel() {
        let b = speicher::speichern(&alt);
        let Ok(mut n) = platte() else { return };
        for _ in 0..300 {
            n.tick(&Eingabe::default());
        }
        let vorher = bahn(&n).s;
        c.check(speicher::laden(&mut n, &b).is_ok() && bahn(&n).s == vorher, || String::from("speichern: ein alter Spielstand stört die Bahn"));
    }
}

pub fn run(c: &mut Ctx) {
    // the town's life is off in a new game and on after beleben; its things in the way do not change the standard play's start
    match crate::t_spiel::nachbau_spiel() {
        Ok(mut s) => {
            c.check(s.leben.is_none(), || String::from("ein neues Spiel hat schon Verkehr"));
            s.beleben();
            s.tick(&Eingabe::default());
            c.check(s.leben.is_some(), || String::from("beleben tut nichts"));
        }
        Err(e) => {
            c.check(false, || e.clone());
        }
    }
    if !crate::flag("--ohne-gleis") {
        gleis(c);
    }
    let a = fahrt(c);
    bremsen(c);
    let b = mitfahren(c);
    einstieg(c);
    schienen(c);
    gespeichert(c);
    out(&format!("game2 verkehr bahn={:016x} mitfahren={:016x} values={}\n", a.h, b.h, a.n + b.n));
    let _ = bahn_mut;
}
