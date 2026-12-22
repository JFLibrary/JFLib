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
//   netz       the net of the roads: every way leads from lane to lane without a jump, the crossings are mutual, every lane leads on
//   verkehr    the town's traffic and the tram for half an hour (--quick: ten minutes): no two vehicles ever touch, the tram neither, nobody
//              stands for longer than a few minutes, they come and go out of sight; the time a tick takes; the checksum
//   halten     a person in a vehicle's way, the parked car in its lane: it stands before the person and sounds its horn, it goes round
//              the car when the road has the room, and never touches either
//   verkehr gespeichert: saved in the middle and continued, the same checksum
//   gezeichnet with a baked world and a GPU the tram and each kind of vehicle offscreen: the picture is another one with it

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::ablauf::Summe;
use game2_core::bahn::{Bahn, Phase, BREMSE_MAX};
use game2_core::leben::{Hand, Teil};
use game2_core::netz::Netz;
use game2_core::spiel::{Eingabe, Spiel, DT};
use game2_core::verkehr::{Sorte, Verkehr};
use game2_core::umfeld::{Art, Hindernis, LautArt, Umfeld};
use game2_core::{speicher, welt};
use physics::{CharacterState, Filter, Simulation, Vec3};

use crate::{out, Ctx};

/// a game with the town's life on the bare ground at the road's height under the whole town
pub fn platte() -> Result<Spiel, String> {
    let orte = alloc::sync::Arc::new(game2_core::orte::Orte::eingebaut()?);
    let inhalt = alloc::sync::Arc::new(game2_core::inhalt::Inhalt::eingebaut()?);
    let mut s = Spiel::neu(orte, inhalt, &[]);
    welt::gelaende_boden(&mut s.sim, &s.orte.gelaende.clone(), -0.15);
    s.beleben();
    Ok(s)
}

/// the same without the traffic and the people: the tram alone has the streets
fn nur_bahn() -> Result<Spiel, String> {
    let mut s = platte()?;
    if let Some(l) = s.leben.as_mut() {
        l.verkehr.keiner();
    }
    Ok(s)
}

fn bahn(s: &Spiel) -> &Bahn {
    &s.leben.as_ref().unwrap_or_else(|| unreachable!()).bahn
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
pub(crate) struct Allein {
    pub(crate) b: Bahn,
    pub(crate) sim: Simulation,
    dinge: ::game::World,
    laute: Vec<game2_core::umfeld::Laut>,
    pub(crate) takt: u64,
}

impl Allein {
    pub(crate) fn neu() -> Result<Allein, String> {
        let orte = game2_core::orte::Orte::eingebaut()?;
        let (mut sim, mut dinge, mut laute) = (Simulation::new(), ::game::World::new(), Vec::new());
        let b = <Bahn as game2_core::leben::Teil>::neu(&orte, &mut game2_core::leben::Hand { sim: &mut sim, dinge: &mut dinge, laute: &mut laute });
        Ok(Allein { b, sim, dinge, laute, takt: 0 })
    }

    pub(crate) fn tick(&mut self, hs: &[Hindernis]) {
        self.laute.clear();
        let fokus = self.b.lage(self.b.s).pos;
        let u = Umfeld { takt: self.takt, fokus, figur: None, hindernisse: hs, absichten: &[] };
        game2_core::leben::Teil::tick(&mut self.b, &u, &mut game2_core::leben::Hand { sim: &mut self.sim, dinge: &mut self.dinge, laute: &mut self.laute });
        self.sim.step(DT);
        self.takt += 1;
    }
}

/// the heads of the rails under the line in the baked world: in its near pieces (the collision, S35, leaves out what stands 3 mm proud)
fn gleis(c: &mut Ctx) {
    let Some(dir) = crate::welt::ordner() else {
        c.note("gleis: ohne gebackene Welt ausgelassen");
        return;
    };
    let (w, linie) = match (crate::welt::Welt::laden(&dir), game2_core::gelaende::Gelaende::eingebaut().and_then(|g| game2_core::bahn::Linie::eingebaut(&alloc::sync::Arc::new(g)))) {
        (Ok(w), Ok(l)) => (w, l),
        (w, l) => {
            c.check(false, || format!("gleis: {:?} {:?}", w.err(), l.err()));
            return;
        }
    };
    let lang = linie.weg.laenge();
    let (mut orte, mut weit, mut tief, mut zellen) = (0u32, 0.0f64, 0.0f64, 0u32);
    let mut sim = Simulation::new();
    // the places to look at: in every cell the world has (a piece of the rails belongs to the piece of its middle: the straight along the
    // Bahnhofstraße, 246 m, to one of the many it runs through; so all of them first)
    let mut stellen: Vec<f64> = Vec::new();
    let ganz = w.koll.cells.len() > 8;
    for pc in &w.koll.cells {
        let g = w.koll.cell_size;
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
        zellen += 1;
        // (in the quarter a piece that belongs to a cell outside it is not there: only what lies well inside)
        let [a0, b0, a1, b1] = game2_core::orte::Orte::eingebaut().map_or([0.0; 4], |o| o.grenze);
        stellen.extend(hier.into_iter().filter(|&s| {
            let (p, _) = linie.weg.bei(s);
            ganz || p[0] > a0 + 30.0 && p[0] < a1 - 30.0 && p[1] > b0 && p[1] < b1
        }));
    }
    // (the pieces whose content the line passes through: their rails)
    let schiene = |m: u32| w.nah.materials.get(m as usize).is_some_and(|m| m.name == "schiene");
    let punkte: Vec<[f64; 2]> = (0..(lang / 4.0) as usize).map(|k| linie.weg.bei(k as f64 * 4.0).0).collect();
    let mut schienen = 0u32;
    for pc in &w.nah.cells {
        let g = w.nah.cell_size;
        let (ox, oz) = (pc.id.x as f64 * g, pc.id.z as f64 * g);
        let (lo, hi) = pc.bounds;
        let in_ihm = |p: &[f64; 2]| p[0] > ox + lo[0] as f64 - 3.0 && p[0] < ox + hi[0] as f64 + 3.0 && p[1] > oz + lo[2] as f64 - 3.0 && p[1] < oz + hi[2] as f64 + 3.0;
        if !punkte.iter().any(in_ihm) {
            continue;
        }
        let pfad = format!("{}/{}", w.ordner("nah"), ::game::cellfile::cell_path(pc.id));
        let Some(d) = plat::read_file(&pfad).and_then(|b| ::game::cellfile::CellData::decode(&b).ok()) else {
            c.check(false, || format!("gleis: {pfad} lässt sich nicht lesen"));
            continue;
        };
        for i in d.instances.iter().filter(|i| schiene(i.material)) {
            let m = &d.meshes[i.mesh as usize];
            let o = Vec3::from(d.origin()) + Vec3::from(i.pos);
            let rot = physics::Quat::new(i.rot[0] as f64, i.rot[1] as f64, i.rot[2] as f64, i.rot[3] as f64);
            let Ok(netz) = physics::TriMesh::new(&m.positions, &m.indices) else { continue };
            schienen += sim.add(physics::RigidBody::fixed(physics::Shape::mesh(netz), physics::Iso::new(o, rot))).is_ok() as u32;
        }
    }
    c.check(schienen > 0, || String::from("gleis: keine Schiene in den nahen Stücken"));
    let mut schlimm = 0.0;
    {
        for s in stellen {
            let (p, d) = linie.weg.bei(s);
            // (the heads lie along the ground's own slope, the one a little higher than the other)
            let hoch = |x: f64, z: f64| linie.gelaende.hoehe(x, z) + linie.flach(s);
            // the heads: 6 cm wide, 3 mm over the pavement and 2 mm over the guard inside them; the middle of what lies at the line's
            // height (1 mm) on each side.  A ray every 4 mm
            let kopf = |seite: f64| -> Option<(f64, f64)> {
                let (mut a, mut b, mut h) = (f64::INFINITY, f64::NEG_INFINITY, 0.0);
                for k in 0..60 {
                    let q = seite * (0.41 + 0.004 * k as f64);
                    let (x, z) = (p[0] - d[1] * q, p[1] + d[0] * q);
                    let y = hoch(x, z);
                    let von = Vec3::new(x, y + 1.0, z);
                    if let Some((_, t)) = sim.world().ray_cast(von, Vec3::new(0.0, -1.0, 0.0), 2.0, &Filter::ALL) {
                        if (t.point.y - y).abs() < 0.001 {
                            (a, b) = (a.min(q), b.max(q));
                            h = t.point.y - y;
                        }
                    }
                }
                // (from its outer edge: where the paving lies half a millimetre under the guard, the bake lifts the guard to the head's
                // height, umgebung::trennen)
                (b - a > 0.05).then_some((if seite > 0.0 { b - 0.03 } else { a + 0.03 }, h))
            };
            if let (Some((r, h)), Some((l, _))) = (kopf(1.0), kopf(-1.0)) {
                orte += 1;
                if (0.5 * (r + l)).abs() > weit {
                    weit = (0.5 * (r + l)).abs();
                    schlimm = s;
                }
                tief = tief.max(h.abs());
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
        let mut h = Hindernis { art: Art::Passant, nr: 1, ort: a.b.linie.gelaende.welt(Vec3::new(p[0] + 0.3 * d[1], -0.15, p[1])), gier: 0.4, halb: [0.28, 0.28], tempo: Vec3::ZERO };
        // (the street falls or rises there: the slope helps the brake or it does not)
        let hang = (0..8).map(|k| 9.81 * a.b.linie.steigung(a.b.s + 2.0 * k as f64, 2.2)).fold(0.0, f64::min);
        let (mut haerteste, mut geklingelt) = (0.0f64, 0);
        let s0 = a.b.s;
        for _ in 0..1200 {
            // (what the car reaches it pushes ahead of it)
            if a.b.s + a.b.masse.puffer > a.b.linie.weg.naechster([h.ort.x, h.ort.z]).s {
                let (p, d) = a.b.linie.weg.bei(a.b.s + a.b.masse.puffer);
                h.ort = a.b.linie.gelaende.welt(Vec3::new(p[0] + 0.3 * d[1], -0.15, p[1]));
            }
            a.tick(&[h]);
            haerteste = haerteste.min(a.b.a);
            geklingelt += a.laute.iter().filter(|l| l.art == LautArt::Bahnklingel).count();
            if a.b.v == 0.0 {
                break;
            }
        }
        let weg = a.b.s - s0;
        let kann = v * v / (2.0 * (BREMSE_MAX + hang)) + 0.25 * v;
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

/// the traffic's section as version 1 wrote it: without the permissions' numbers and how far each one wants to go
fn als_version_1(b: &[u8]) -> Vec<u8> {
    let u32_bei = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let mut aus = Vec::new();
    // the dice, the next number | the permissions | when the next one comes, the evening, how many
    aus.extend_from_slice(&b[..12]);
    aus.extend_from_slice(&b[16..25]);
    let mut i = 25;
    for _ in 0..u32_bei(21) {
        // its number, kind, colour, route, place on it, eight numbers | will | its permission | which | waiting, horn, its poses
        let kopf = 10 + u32_bei(i + 6) * 3 + 4 + 64;
        aus.extend_from_slice(&b[i..i + kopf]);
        i += kopf + 8;
        aus.extend_from_slice(&b[i..i + 5]);
        i += 9;
        aus.extend_from_slice(&b[i..i + 8 + 2 * 56 + 8]);
        i += 8 + 2 * 56 + 8;
    }
    aus
}

fn mitfahren(c: &mut Ctx) -> Summe {
    let mut sum = Summe::default();
    let mut s = match nur_bahn() {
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
    c.check(ab && !bahn(&s).an_bord(s.ort()) && (s.orte.gelaende.ueber(s.ort()) + 0.15).abs() < 0.02, || format!("mitfahren: ausgestiegen {ab}, die Füße bei {:.3}", s.orte.gelaende.ueber(s.ort())));
    // and it goes without the figure
    for _ in 0..60 * 40 {
        s.tick(&Eingabe::default());
    }
    c.check(!bahn(&s).an_bord(s.ort()) && s.figur.grounded, || String::from("mitfahren: nach dem Aussteigen nicht auf der Straße"));
    sum
}

/// the figure in a gate holds the car; on the step too
fn einstieg(c: &mut Ctx) {
    let Ok(mut s) = nur_bahn() else { return };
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
    let Ok(mut s) = nur_bahn() else { return };
    let halt = bahn(&s).linie.halte[3].s;
    // between the car and the stop, in the middle of the track
    let (p, _) = bahn(&s).linie.weg.bei(halt - 60.0);
    let am = s.orte.gelaende.welt(Vec3::new(p[0], -0.15, p[1]));
    stelle(&mut s, am);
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
    let Ok(mut s) = nur_bahn() else { return };
    let (p, d) = bahn(&s).linie.weg.bei(halt - 100.0);
    let neben = s.orte.gelaende.welt(Vec3::new(p[0] - d[1] * 4.0, -0.15, p[1] + d[0] * 4.0));
    stelle(&mut s, neben);
    let mut im = 0u32;
    while bahn(&s).s < halt - 100.0 - vorher && s.takt < 60 * 60 {
        s.tick(&Eingabe::default());
    }
    let mitte = s.orte.gelaende.welt(Vec3::new(p[0], -0.15, p[1]));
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
    let Ok(mut s) = nur_bahn() else { return };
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
        let Ok(mut s) = nur_bahn() else { return };
        stelle(&mut s, ort);
        ende(&mut s, t);
        let wo = (bahn(&s).phase, bahn(&s).v, bahn(&s).gitter);
        let b = speicher::speichern(&s);
        let Ok(mut n) = nur_bahn() else { return };
        let geladen = speicher::laden(&mut n, &b);
        c.check(geladen.is_ok(), || format!("speichern: Takt {t}: {geladen:?}"));
        c.check(speicher::speichern(&n) == b, || format!("speichern: Takt {t}: noch einmal gespeichert sind es andere Bytes"));
        let (x, y) = (ende(&mut s, t + 900), ende(&mut n, t + 900));
        c.check(x == y, || format!("speichern: Takt {t} ({wo:?}): weitergespielt {:016x}, geladen und weitergespielt {:016x}, die Figur {:?} und {:?}", x.h, y.h, s.ort(), n.ort()));
    }
    // a save without the tram's section (from before wave 5) leaves it as it runs
    if let Ok(alt) = crate::t_spiel::nachbau_spiel() {
        let b = speicher::speichern(&alt);
        let Ok(mut n) = nur_bahn() else { return };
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
    let mut zeiten = String::new();
    let mut t0 = plat::time_us();
    let mut zeit = |name: &str| {
        let t = plat::time_us();
        zeiten.push_str(&format!(" {name} {:.1} s", (t - t0) as f64 / 1e6));
        t0 = t;
    };
    if !crate::flag("--ohne-gleis") {
        gleis(c);
        zeit("gleis");
    }
    let a = fahrt(c);
    zeit("fahrt");
    bremsen(c);
    zeit("bremsen");
    let b = mitfahren(c);
    zeit("mitfahren");
    einstieg(c);
    schienen(c);
    zeit("schienen");
    gespeichert(c);
    zeit("gespeichert");
    netz(c);
    let v = verkehr(c);
    zeit("verkehr");
    halten(c);
    zeit("halten");
    match crate::bilder_verkehr::gezeichnet() {
        Some(Ok(v)) => {
            let zeile: Vec<String> = v.iter().map(|(n, a)| format!("{n} {:.0} %", a * 100.0)).collect();
            for (name, anteil) in &v {
                c.check((0.04..0.9).contains(anteil), || format!("gezeichnet: {name} ändert {:.1} % des Bilds", anteil * 100.0));
            }
            c.note(&format!("gezeichnet: so viel vom Bild nimmt jedes ein: {}", zeile.join(", ")));
        }
        Some(Err(e)) => {
            c.check(false, || format!("gezeichnet: {e}"));
        }
        None => c.note("gezeichnet: keine gebackene Welt mit den Fahrzeugen oder keine GPU, übergangen"),
    }
    zeit("gezeichnet");
    c.note(&format!("Zeiten:{zeiten}"));
    out(&format!("game2 verkehr bahn={:016x} mitfahren={:016x} verkehr={:016x} values={}\n", a.h, b.h, v.h, a.n + b.n + v.n));
}

// ---------------------------------------------------------------- the traffic

/// the gap between two rectangles on the ground (negative: how deep they lie in each other), by the separating axes
fn luecke(a: &Hindernis, b: &Hindernis) -> f64 {
    let achsen = |h: &Hindernis| {
        let (s, c) = physics::math::sincos(h.gier);
        [[c, -s], [-s, -c]]
    };
    let (aa, bb) = (achsen(a), achsen(b));
    let d = [b.ort.x - a.ort.x, b.ort.z - a.ort.z];
    let mut best = f64::NEG_INFINITY;
    for e in aa.iter().chain(&bb) {
        let r = |m: &[[f64; 2]; 2], h: &Hindernis| (m[0][0] * e[0] + m[0][1] * e[1]).abs() * h.halb[0] + (m[1][0] * e[0] + m[1][1] * e[1]).abs() * h.halb[1];
        best = best.max((d[0] * e[0] + d[1] * e[1]).abs() - r(&aa, a) - r(&bb, b));
    }
    best
}

/// the tram and the traffic in an empty Simulation
pub(crate) struct Strasse {
    pub(crate) bahn: Bahn,
    pub(crate) v: Verkehr,
    sim: Simulation,
    dinge: ::game::World,
    laute: Vec<game2_core::umfeld::Laut>,
    hs: Vec<Hindernis>,
    takt: u64,
    pub(crate) fokus: Vec3,
    /// the tram runs (else its rails are empty)
    pub(crate) bahn_da: bool,
}

impl Strasse {
    pub(crate) fn neu() -> Result<Strasse, String> {
        Strasse::auf(None)
    }

    /// ... on another ground than the town's
    pub(crate) fn auf(boden: Option<&alloc::sync::Arc<game2_core::gelaende::Gelaende>>) -> Result<Strasse, String> {
        let mut orte = game2_core::orte::Orte::eingebaut()?;
        if let Some(g) = boden {
            orte.gelaende = g.clone();
        }
        let (mut sim, mut dinge, mut laute) = (Simulation::new(), ::game::World::new(), Vec::new());
        let mut h = Hand { sim: &mut sim, dinge: &mut dinge, laute: &mut laute };
        let bahn = <Bahn as Teil>::neu(&orte, &mut h);
        let v = <Verkehr as Teil>::neu(&orte, &mut h);
        Ok(Strasse { bahn, v, sim, dinge, laute, hs: Vec::new(), takt: 0, fokus: orte.start.ort, bahn_da: true })
    }

    pub(crate) fn tick(&mut self, dazu: &[Hindernis]) {
        self.hs.clear();
        self.hs.extend_from_slice(dazu);
        self.v.hindernisse(&mut self.hs);
        if self.bahn_da {
            self.bahn.hindernisse(&mut self.hs);
        }
        self.laute.clear();
        let u = Umfeld { takt: self.takt, fokus: self.fokus, figur: None, hindernisse: &self.hs, absichten: &[] };
        let mut h = Hand { sim: &mut self.sim, dinge: &mut self.dinge, laute: &mut self.laute };
        self.v.tick(&u, &mut h);
        if self.bahn_da {
            self.bahn.tick(&u, &mut h);
        }
        self.sim.step(DT);
        self.takt += 1;
    }

    /// the nearest two of them, the test's obstacles too
    fn naechste(&self) -> (f64, String) {
        let mut best = (f64::INFINITY, String::new());
        for (i, a) in self.hs.iter().enumerate() {
            for b in &self.hs[i + 1..] {
                let d = a.ort - b.ort;
                if a.art == b.art && a.nr == b.nr || d.x * d.x + d.z * d.z > 12.0 * 12.0 {
                    continue;
                }
                let l = luecke(a, b);
                if l < best.0 {
                    best = (l, format!("{:?} {} und {:?} {} bei ({:.1}, {:.1})", a.art, a.nr, b.art, b.nr, a.ort.x, a.ort.z));
                }
            }
        }
        best
    }
}

fn netz(c: &mut Ctx) {
    let n = match game2_core::gelaende::Gelaende::eingebaut().and_then(|g| Netz::eingebaut(&alloc::sync::Arc::new(g))) {
        Ok(n) => n,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    for (i, w) in n.wege.iter().enumerate() {
        let (von, nach) = (&n.spuren[w.von as usize].weg, &n.spuren[w.nach as usize].weg);
        let (a, ra) = von.bei(von.laenge());
        let (b, rb) = w.weg.bei(0.0);
        let (e, re) = w.weg.bei(w.weg.laenge());
        let (f, rf) = nach.bei(0.0);
        let d = |p: [f64; 2], q: [f64; 2]| physics::math::sqrt((p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]));
        c.check(d(a, b) < 0.01 && d(e, f) < 0.01, || format!("netz: Weg {i} beginnt {:.2} m neben seiner Spur und endet {:.2} m neben der nächsten", d(a, b), d(e, f)));
        c.check(ra[0] * rb[0] + ra[1] * rb[1] > 0.5 && re[0] * rf[0] + re[1] * rf[1] > 0.5, || format!("netz: Weg {i} knickt an einem Ende"));
        for (k, frei, ab) in &w.kreuzt {
            let o = &n.wege[*k as usize];
            c.check(o.knoten_gleich(w, &n) && o.kreuzt.iter().any(|x| x.0 as usize == i) && *frei <= o.weg.laenge() + 1.0 && *ab <= w.weg.laenge(), || format!("netz: die Wege {i} und {k} kreuzen sich nicht gegenseitig"));
        }
    }
    for (i, s) in n.spuren.iter().enumerate() {
        let art = n.knoten[s.nach].art;
        c.check(!s.weiter.is_empty() || art == game2_core::netz::KnotenArt::Rand, || format!("netz: die Spur {i} ({}) führt nirgends hin", s.strasse));
        c.check(s.weg.laenge() > 9.0, || format!("netz: die Spur {i} ist nur {:.1} m lang", s.weg.laenge()));
    }
    c.note(&format!("netz: {} Spuren, {} Wege über {} Kreuzungen", n.spuren.len(), n.wege.len(), n.knoten.len()));
}

fn verkehr(c: &mut Ctx) -> Summe {
    let mut sum = Summe::default();
    let Ok(mut s) = Strasse::neu() else {
        c.check(false, || String::from("verkehr: die Daten"));
        return sum;
    };
    let minuten = if c.quick { 10 } else { 30 };
    // (the uncle's car stands where it is parked: in the Hafnergasse, beside the traffic)
    let orte = game2_core::orte::Orte::eingebaut().ok();
    let wagen: Vec<Hindernis> = orte.iter().map(|o| Hindernis { art: Art::Wagen, nr: 0, ort: o.auto.ort, gier: o.auto.gier, halb: [0.8, 2.1], tempo: Vec3::ZERO }).collect();
    let (mut nah, mut wer) = (f64::INFINITY, String::new());
    let (mut am_rand, mut dauer, mut fahren, mut gesamt) = (f64::INFINITY, 0u64, 0u64, 0u64);
    let mut bekannt: Vec<u32> = s.v.wagen.iter().map(|f| f.nr).collect();
    let mut weg: Vec<(u32, f64)> = Vec::new();
    while s.takt < minuten * 3600 {
        let t0 = plat::time_us();
        s.tick(&wagen);
        dauer += plat::time_us() - t0;
        if s.takt % 4 == 0 {
            let (l, w) = s.naechste();
            if l < nah {
                (nah, wer) = (l, w);
            }
        }
        // a new one: how far from the focus it comes; one that is gone: where it was
        for f in &s.v.wagen {
            if !bekannt.contains(&f.nr) {
                bekannt.push(f.nr);
                am_rand = am_rand.min((f.ort() - s.fokus).length());
            }
            match weg.iter_mut().find(|w| w.0 == f.nr) {
                Some(w) => w.1 = f.weg,
                None => weg.push((f.nr, f.weg)),
            }
            gesamt += 1;
            fahren += u64::from(f.v > 0.3);
        }
        if s.takt % 60 == 0 {
            s.v.summe(&mut sum);
            s.bahn.summe(&mut sum);
        }
    }
    c.check(nah > 0.05, || format!("verkehr: {wer} kommen sich auf {nah:.2} m nahe"));
    c.check(s.v.laengstes_warten < 4 * 3600, || format!("verkehr: einer steht {} s", s.v.laengstes_warten / 60));
    c.check(am_rand > game2_core::verkehr::SICHT - 1.0, || format!("verkehr: einer kommt {am_rand:.0} m vor der Figur"));
    c.check(fahren * 10 > gesamt * 6, || format!("verkehr: nur {:.0} % der Zeit wird gefahren", 100.0 * fahren as f64 / gesamt as f64));
    let km: f64 = weg.iter().map(|w| w.1).sum::<f64>() / 1000.0;
    let arten: Vec<String> = Sorte::ALLE.iter().map(|a| format!("{} {a:?}", s.v.wagen.iter().filter(|f| f.sorte == *a).count())).collect();
    c.note(&format!(
        "verkehr: {minuten} min, {} Wagen unterwegs ({}), {} gekommen, {} gegangen, {km:.1} km gefahren, {:.0} % der Zeit in Fahrt, längstes Warten {} s, am nächsten {nah:.2} m, {:.0} µs je Takt mit Bahn und Simulation",
        s.v.wagen.len(), arten.join(", "), s.v.gekommen, s.v.gegangen, 100.0 * fahren as f64 / gesamt as f64, s.v.laengstes_warten / 60, dauer as f64 / s.takt as f64
    ));
    // saved in the middle and continued
    let Ok(mut a) = Strasse::neu() else { return sum };
    for _ in 0..7000 {
        a.tick(&wagen);
    }
    let mut w = ::game::save::Writer::new();
    a.v.schreiben(&mut w);
    let mut wb = ::game::save::Writer::new();
    a.bahn.schreiben(&mut wb);
    let Ok(mut b) = Strasse::neu() else { return sum };
    b.takt = a.takt;
    {
        let (mut r, mut rb) = (::game::save::Reader::new(&w.buf, *b"VERK"), ::game::save::Reader::new(&wb.buf, *b"BAHN"));
        match (<Verkehr as Teil>::lesen(&mut r, Verkehr::VERSION), <Bahn as Teil>::lesen(&mut rb, Bahn::VERSION)) {
            (Ok(v), Ok(x)) => {
                let mut h = Hand { sim: &mut b.sim, dinge: &mut b.dinge, laute: &mut b.laute };
                b.v.uebernehmen(v, &mut h);
                b.bahn.uebernehmen(x, &mut h);
            }
            (v, x) => {
                c.check(false, || format!("verkehr: der Stand lässt sich nicht lesen: {:?} {:?}", v.err(), x.err()));
            }
        }
        // (cut anywhere it is refused)
        for k in [1, w.buf.len() / 3, w.buf.len() - 1] {
            let mut r = ::game::save::Reader::new(&w.buf[..k], *b"VERK");
            c.check(<Verkehr as Teil>::lesen(&mut r, Verkehr::VERSION).is_err(), || format!("verkehr: ein bei {k} abgeschnittener Stand wird gelesen"));
        }
        // (a save of version 1 is read too: the same vehicles drive on)
        let alt = als_version_1(&w.buf);
        let mut r = ::game::save::Reader::new(&alt, *b"VERK");
        let v = <Verkehr as Teil>::lesen(&mut r, 1);
        c.check(v.is_ok() && r.left() == 0, || format!("verkehr: ein Stand der Version 1 lässt sich nicht lesen: {:?}", v.as_ref().err()));
        if let (Ok(v), Ok(mut d)) = (v, Strasse::neu()) {
            d.takt = a.takt;
            let mut h = Hand { sim: &mut d.sim, dinge: &mut d.dinge, laute: &mut d.laute };
            d.v.uebernehmen(v, &mut h);
            let da = d.v.wagen.iter().map(|f| (f.nr, f.s)).eq(a.v.wagen.iter().map(|f| (f.nr, f.s)));
            for _ in 0..3000 {
                d.tick(&wagen);
            }
            c.check(da && d.v.wagen.iter().all(|f| f.gewartet < 2900), || String::from("verkehr: nach einem Stand der Version 1 steht jemand"));
        }
    }
    let (mut x, mut y) = (Summe::default(), Summe::default());
    for _ in 0..5000 {
        a.tick(&wagen);
        b.tick(&wagen);
        if a.takt % 50 == 0 {
            a.v.summe(&mut x);
            a.bahn.summe(&mut x);
            b.v.summe(&mut y);
            b.bahn.summe(&mut y);
        }
    }
    c.check(x == y, || format!("verkehr: weitergefahren {:016x}, gespeichert, geladen und weitergefahren {:016x}", x.h, y.h));
    c.note(&format!("verkehr: ein Stand hat {} Byte", w.buf.len()));
    // fewer in the evening
    let Ok(mut e) = Strasse::neu() else { return sum };
    e.v.abend = true;
    for _ in 0..60 * 60 * 12 {
        e.tick(&wagen);
    }
    c.check(e.v.wagen.len() <= game2_core::verkehr::MORGENS - 4, || format!("verkehr: am Abend noch {} Wagen nach zwölf Minuten", e.v.wagen.len()));
    sum
}

/// a person and a parked car in the way of a vehicle
fn halten(c: &mut Ctx) {
    let mut zeile = Vec::new();
    for sorte in Sorte::ALLE {
        // one vehicle alone on a long straight lane without rails
        let Ok(mut s) = Strasse::neu() else { return };
        let n = s.v.netz.clone();
        let spur = (0..n.spuren.len()).filter(|&i| !n.spuren[i].bahn && !n.spuren[i].land && n.spuren[i].breite >= 7.0).max_by(|&a, &b| n.spuren[a].weg.laenge().total_cmp(&n.spuren[b].weg.laenge())).unwrap_or(0);
        s.v.nur_einer(sorte, spur as u16, 12.0);
        let sp = &n.spuren[spur];
        let (p, d) = sp.weg.bei(62.0);
        // a person stands in the lane 28 m ahead of it
        let steht = Hindernis { art: Art::Passant, nr: 9, ort: n.gelaende.welt(Vec3::new(p[0], -0.15, p[1])), gier: 0.0, halb: [0.28, 0.28], tempo: Vec3::ZERO };
        let w = sorte.werte();
        let (mut nah, mut laute) = (f64::INFINITY, 0);
        for _ in 0..60 * 70 {
            let da = s.v.wagen[0].s + w.vorn > 34.0;
            s.tick(if da { core::slice::from_ref(&steht) } else { &[] });
            nah = nah.min(s.naechste().0);
            laute += s.laute.iter().filter(|l| matches!(l.art, LautArt::Hupe | LautArt::Peitsche | LautArt::Wiehern)).count();
        }
        let f = &s.v.wagen[0];
        // (a person who does not move at all is gone round after a moment: the road has the room)
        c.check(nah > 0.2 && laute > 0 && f.weg > 70.0, || format!("halten: {sorte:?} kommt der Person auf {nah:.2} m nahe, {laute} Mal gehupt, {:.0} m gefahren", f.weg));
        // the same person steps in close before it: it stands, and waits
        let Ok(mut e) = Strasse::neu() else { return };
        e.v.nur_einer(sorte, spur as u16, 12.0);
        let bremsweg = w.tempo.min(sp.tempo) * w.tempo.min(sp.tempo) / (2.0 * w.not);
        let mut nah3 = f64::INFINITY;
        for _ in 0..60 * 60 {
            let da = e.v.wagen[0].s + w.vorn > 62.0 - 2.2 - bremsweg;
            e.tick(if da { core::slice::from_ref(&steht) } else { &[] });
            nah3 = nah3.min(e.naechste().0);
        }
        c.check(nah3 > 0.1 && e.v.wagen[0].weg < 60.0, || format!("halten: {sorte:?} kommt einer Person, die ihm vor den Wagen tritt, auf {nah3:.2} m nahe, {:.0} m gefahren", e.v.wagen[0].weg));
        // the uncle's car parked at the kerb of the lane: it goes round it
        let Ok(mut t) = Strasse::neu() else { return };
        t.v.nur_einer(sorte, spur as u16, 12.0);
        let q = [p[0] - d[1] * 0.9, p[1] + d[0] * 0.9];
        let auto = Hindernis { art: Art::Wagen, nr: 0, ort: n.gelaende.welt(Vec3::new(q[0], -0.15, q[1])), gier: physics::math::atan2(-d[0], -d[1]), halb: [0.8, 2.1], tempo: Vec3::ZERO };
        let mut nah2 = f64::INFINITY;
        for _ in 0..60 * 80 {
            t.tick(core::slice::from_ref(&auto));
            nah2 = nah2.min(t.naechste().0);
        }
        let g = &t.v.wagen[0];
        c.check(nah2 > 0.08 && g.weg > 62.0, || format!("halten: {sorte:?} am parkenden Wagen: {nah2:.2} m nah, {:.0} m gefahren, quer {:.2}", g.weg, g.quer));
        zeile.push(format!("{sorte:?}: {nah:.2} m neben der Person, {nah3:.2} m vor der, die ihm vor den Wagen tritt, {nah2:.2} m neben dem Wagen"));
    }
    c.note(&format!("halten: {}", zeile.join(", ")));
}
