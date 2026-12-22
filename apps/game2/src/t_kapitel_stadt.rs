// t_kapitel_stadt -- (wave 5, the story) the part of the group kapitel that needs the whole baked town, with its people, its traffic
// and its tram around the story:
//
//   orte        every person, thing and place of kapitel_orte.jfs against the town: the ground under the feet, nothing standing there,
//               room for the player before them, a way of the people's net near by, no lane and no rail; the customers' ways
//   film        the arrival tick by tick: nobody in a wall, the feet on the ground, no camera in a wall or in a person, the passers-by
//               not in the figures; skipped after a second it ends in the same place
//   wege        from the market on foot to everybody of the story in the town
//   kapitel1    the first chapter by inputs alone, on foot and by tram: from the station to the market, the key, Lindner's watch
//   besuch      the customers who come in person through the people on the square, to the counter and away again
//
// (without the baked town it says so; --welt build/game2-stadt)

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::cells::Cell;
use game2_core::bahn::Phase;
use game2_core::erzaehlung::Erzaehlung;
use game2_core::inhalt::Inhalt;
use game2_core::kapitel::{Gastphase, HALTEN};
use game2_core::orte::Orte;
use game2_core::reparatur::Laden;
use game2_core::spiel::{Eingabe, Spiel};
use game2_core::umfeld::Art;
use game2_core::wege::Netz;
use game2_core::welt::{Zellkoerper, EBENE_TUER, EBENE_WELT};
use physics::{Filter, Iso, Shape, Vec3};

use crate::t_kapitel::Held;
use crate::welt::Welt;
use crate::Ctx;

fn weit(a: Vec3, b: Vec3) -> f64 {
    physics::math::sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z))
}

/// the town's collision around the figure, as the window streams it
struct Boden<'a> {
    w: &'a Welt,
    zk: Zellkoerper,
    zuletzt: Option<Vec3>,
}

impl<'a> Boden<'a> {
    fn neu(w: &'a Welt) -> Boden<'a> {
        Boden { w, zk: Zellkoerper::neu(), zuletzt: None }
    }

    /// what comes within 96 m of a point is there, what is beyond 140 m is gone
    fn um(&mut self, s: &mut Spiel, p: Vec3) {
        if self.zuletzt.is_some_and(|q| weit(p, q) < 8.0) {
            return;
        }
        self.zuletzt = Some(p);
        let ab = |id| {
            let [x0, z0, x1, z1] = self.w.inhalt(id);
            let (dx, dz) = ((x0 - p.x).max(p.x - x1).max(0.0), (z0 - p.z).max(p.z - z1).max(0.0));
            physics::math::sqrt(dx * dx + dz * dz)
        };
        for id in self.zk.zellen() {
            if ab(id) > 140.0 {
                self.zk.verbergen(id, &mut s.sim);
            }
        }
        for c in &self.w.koll.cells {
            if ab(c.id) > 96.0 || self.zk.hat(c.id) {
                continue;
            }
            let zelle = plat::read_file(&format!("{}/{}", self.w.ordner("koll"), game::cellfile::cell_path(c.id))).and_then(|b| <Cell as game::Asset>::decode(&b, &mut |_| None).ok());
            if let Some(z) = zelle {
                self.zk.zeigen(c.id, &z.bodies, &mut s.sim);
            }
        }
    }
}

/// the whole town with all its life and the story, before the arrival; its ground comes with Boden
fn spiel(w: &Welt) -> Result<Spiel, String> {
    let orte = Arc::new(Orte::eingebaut()?);
    let innen = crate::welt::Innen::aus(&w.werkstatt, &orte)?;
    let mut s = Spiel::neu(orte, Arc::new(Inhalt::eingebaut()?), &innen.nutz);
    game2_core::welt::statisch(&mut s.sim, &innen.pos, &innen.idx).ok_or("die Möbel der Werkstatt: kein gültiges Netz")?;
    s.einrichten(Arc::new(game2_core::geraete::Daten::eingebaut()?));
    s.beleben_mit(crate::bild_leute::zahlen());
    let e = Erzaehlung::eingebaut(&s.orte.gelaende)?;
    s.erzaehlen(Arc::new(e));
    Ok(s)
}

/// the ground's height under a point
fn boden(s: &Spiel, p: Vec3) -> Option<f64> {
    s.sim.world().ray_cast(p + Vec3::new(0.0, 0.6, 0.0), Vec3::new(0.0, -1.0, 0.0), 3.0, &Filter::mask(EBENE_WELT)).map(|(_, h)| h.point.y)
}

/// a person's body of radius r fits at p (the feet), kerbs apart
fn frei(s: &Spiel, p: Vec3, r: f64, ebenen: u32) -> bool {
    let mut im = Vec::new();
    s.sim.world().overlap(&Shape::capsule(0.80 - r, r), &Iso::at(p + Vec3::new(0.0, 1.05, 0.0)), &Filter::mask(ebenen), &mut im);
    im.is_empty()
}

/// the nearest place on the people's ways: the way, how far along, how far off
fn am_weg(n: &Netz, p: Vec3) -> (u16, f64, f64) {
    let mut best = (0, 0.0, f64::INFINITY);
    for (i, k) in n.kanten.iter().enumerate() {
        let (s, d, _, _) = n.naechste(i as u16, p, k.von, u32::MAX / 4);
        if d < best.2 {
            best = (i as u16, s, d);
        }
    }
    best
}

fn orte(c: &mut Ctx, w: &Welt, s: &mut Spiel) {
    let mut grund = Boden::neu(w);
    let d = s.kapitel.as_ref().map(|k| k.daten.clone()).unwrap_or_else(|| Arc::new(Erzaehlung::eingebaut(&s.orte.gelaende).unwrap_or_else(|e| panic!("{e}"))));
    let Some(l) = s.leben.as_ref() else { return };
    let netz = l.passanten.netz.clone();
    let strassen = l.verkehr.netz.clone();
    let linie = l.bahn.linie.clone();
    let mut alle: Vec<(String, Vec3, f64, bool)> = Vec::new();
    for m in &d.leute {
        for (i, st) in m.stellen.iter().enumerate() {
            if let Some(o) = d.stelle(st) {
                alle.push((format!("{} {i}", m.name), o.ort, o.gier, true));
            }
        }
    }
    for x in &d.dinge {
        if let Some(o) = d.ort(&x.ort) {
            alle.push((x.name.clone(), o.ort, o.gier, false));
        }
    }
    let mut fehlt = 0;
    for (n, _) in &d.orte {
        fehlt += u32::from(d.ort(n).is_none());
    }
    c.note(&format!("orte: {} Stellen, {fehlt} Orte gibt es noch nicht", alle.len()));
    for (name, ort, gier, mensch) in &alle {
        grund.um(s, *ort);
        let b = boden(s, *ort);
        c.check(b.is_some_and(|b| (b - ort.y).abs() < 0.021), || format!("{name} bei ({:.2}, {:.2}): der Boden auf {b:?} statt {:.2}", ort.x, ort.z, ort.y));
        if *mensch {
            c.check(frei(s, *ort, 0.25, EBENE_WELT | EBENE_TUER), || format!("{name} steht in etwas bei ({:.2}, {:.2})", ort.x, ort.z));
        }
        // where the player stands before them, and one step further back
        let (sn, cs) = physics::math::sincos(*gier);
        for v in [1.0, 1.6] {
            let p = *ort + Vec3::new(-sn * v, 0.0, -cs * v);
            let b = boden(s, p);
            c.check(b.is_some_and(|b| (b - ort.y).abs() < 0.2), || format!("{v} m vor {name}: der Boden auf {b:?}"));
            let p = Vec3::new(p.x, b.unwrap_or(p.y), p.z);
            c.check(frei(s, p, 0.3, EBENE_WELT), || format!("{v} m vor {name} steht etwas"));
        }
        let (k, bei, ab) = am_weg(&netz, *ort);
        c.check(ab < if *mensch { 12.0 } else { 20.0 }, || format!("{name}: der nächste Weg ist {ab:.1} m weit"));
        // out of the middle of a narrow way (people walk round them)
        let eng = netz.lage(k, bei).frei;
        if *mensch {
            c.check(ab > 0.45 || eng > 1.2, || format!("{name} steht mitten auf einem engen Weg ({ab:.2} m daneben, {eng:.2} m frei)"));
        }
        let auto = strassen.spuren.iter().map(|sp| sp.weg.naechster([ort.x, ort.z]).abstand).fold(f64::INFINITY, f64::min);
        c.check(auto > 1.5, || format!("{name} steht {auto:.2} m neben der Mitte einer Fahrspur"));
        let gleis = linie.weg.naechster([ort.x, ort.z]).abstand;
        c.check(gleis > 1.7, || format!("{name} steht {gleis:.2} m neben der Mitte des Gleises"));
        c.note(&format!("{name}: Weg {ab:.1} m, Fahrspur {auto:.1} m, Gleis {gleis:.1} m"));
    }
    // the customers' ways, with the door open
    let w = s.orte.werkstatt.clone();
    grund.um(s, w.welt(Vec3::new(4.0, 0.0, 0.0)));
    for (i, weg) in d.besuch.wege.iter().enumerate() {
        for q in weg.windows(2) {
            let n = 1 + (weit(Vec3::new(q[0][0], 0.0, q[0][1]), Vec3::new(q[1][0], 0.0, q[1][1])) / 0.25) as usize;
            for k in 0..=n {
                let t = k as f64 / n as f64;
                let p = w.welt(Vec3::new(q[0][0] + (q[1][0] - q[0][0]) * t, 0.15, q[0][1] + (q[1][1] - q[0][1]) * t));
                let b = boden(s, p);
                c.check(b.is_some_and(|b| (-0.2..0.35).contains(&b)), || format!("Kundenweg {i} bei ({:.2}, {:.2}): der Boden auf {b:?}", p.x, p.z));
                let p = Vec3::new(p.x, b.unwrap_or(0.0), p.z);
                c.check(frei(s, p, 0.22, EBENE_WELT), || format!("Kundenweg {i}: bei ({:.2}, {:.2}), im Haus ({:.2}, {:.2}), steht etwas", p.x, p.z, q[0][0] + (q[1][0] - q[0][0]) * t, q[0][1] + (q[1][1] - q[0][1]) * t));
            }
        }
    }
}

/// what the cutscene showed at a tick that must not be seen: a camera in a wall, a figure in the ground
fn film(c: &mut Ctx, w: &Welt) {
    let mut ende: Vec<Vec3> = Vec::new();
    for ueber in [false, true] {
        let mut s = match spiel(w) {
            Ok(s) => s,
            Err(e) => {
                c.check(false, || e);
                return;
            }
        };
        s.ankommen();
        let namen: Vec<String> = s.kapitel.as_ref().and_then(|k| k.film.as_ref().map(|f| k.daten.filme[f.nr].tl.figures.clone())).unwrap_or_default();
        let (mut n, mut kamera_nah, mut figur_nah, mut stumm) = (0u32, f64::INFINITY, f64::INFINITY, 0u32);
        let mut grund = Boden::neu(w);
        while s.im_film() && n < 9000 {
            // (the window loads around the figure and what the camera sees)
            let da = s.ort();
            grund.um(&mut s, da);
            s.tick(&Eingabe { bremse: ueber && n > 60, ..Eingabe::default() });
            n += 1;
            let Some(k) = s.kapitel.as_ref() else { break };
            let Some(f) = k.film.as_ref() else { break };
            let leute: Vec<Vec3> = s.leben.as_ref().map(|l| l.passanten.leute.iter().filter(|p| p.nah && !matches!(p.tun, game2_core::passanten::Tun::Drin { .. })).map(|p| p.ort).collect()).unwrap_or_default();
            let dunkel = k.schwarz() >= 1.0;
            if let Some(v) = f.kamera.filter(|_| !dunkel) {
                let mut im = Vec::new();
                s.sim.world().overlap(&Shape::sphere(0.16), &Iso::at(v.eye), &Filter::mask(EBENE_WELT | EBENE_TUER), &mut im);
                c.check(im.is_empty(), || format!("Takt {}: die Kamera steckt bei ({:.2}, {:.2}, {:.2}) in etwas", f.takt, v.eye.x, v.eye.y, v.eye.z));
                let nah = s.sim.world().ray_cast(v.eye, v.forward, 1.2, &Filter::mask(EBENE_WELT)).is_some();
                c.check(!nah, || format!("Takt {}: die Kamera sieht gegen eine Wand", f.takt));
                let d = leute.iter().filter(|_| s.orte.gelaende.ueber(v.eye) < 2.2).map(|p| weit(*p, v.eye)).fold(f64::INFINITY, f64::min);
                kamera_nah = kamera_nah.min(d);
            }
            let takt = f.takt;
            for (i, nm) in namen.iter().enumerate() {
                // (the player's figure is the first: it is the game's own)
                let (ort, da) = if nm == "held" { (s.ort(), k.held_sichtbar()) } else { f.figuren.get(i - usize::from(namen.iter().any(|n| n == "held"))).map_or((Vec3::ZERO, false), |x| (x.ort, x.da)) };
                if !da || dunkel {
                    continue;
                }
                // (in the carriage and on its steps the ground is the train's)
                if s.orte.gelaende.ueber(ort) > 0.36 || (nm == "held" && ort.x < -789.9) {
                    continue;
                }
                let b = boden(&s, ort);
                if !b.is_some_and(|b| (b - ort.y).abs() < 0.03) {
                    stumm += 1;
                    if stumm < 5 {
                        c.check(false, || format!("Takt {takt}: {nm} bei ({:.2}, {:.2}) auf {:.2}, der Boden auf {b:?}", ort.x, ort.z, ort.y));
                    }
                }
                c.check(frei(&s, ort, 0.2, EBENE_WELT | EBENE_TUER), || format!("Takt {takt}: {nm} steckt bei ({:.2}, {:.2}) in etwas", ort.x, ort.z));
                figur_nah = figur_nah.min(leute.iter().map(|p| weit(*p, ort)).fold(f64::INFINITY, f64::min));
            }
        }
        for _ in 0..90 {
            s.tick(&Eingabe::default());
        }
        let da = s.ort();
        c.check(!s.im_film() && s.figur.grounded, || format!("nach der Ankunft: im Film {}, auf dem Boden {}", s.im_film(), s.figur.grounded));
        c.check(boden(&s, da).is_some_and(|b| (b - da.y).abs() < 0.03), || format!("nach der Ankunft steht die Figur bei {da:?}"));
        if !ueber {
            c.check(kamera_nah > 0.5, || format!("ein Passant geht {kamera_nah:.2} m an der Kamera vorbei"));
            c.check(figur_nah > 0.4, || format!("ein Passant geht {figur_nah:.2} m an einer Figur der Szene vorbei"));
            c.note(&format!("film: {n} Takte, der nächste Passant {kamera_nah:.2} m von der Kamera, {figur_nah:.2} m von einer Figur"));
        } else {
            c.check(n < 60 + HALTEN + 240, || format!("überspringen dauert {n} Takte"));
        }
        ende.push(da);
    }
    if let [a, b] = ende[..] {
        c.check(weit(a, b) < 0.05, || format!("übersprungen steht die Figur bei {b:?} statt {a:?}"));
    }
}

/// the player waits for the tram at a stop and gets on, rides to `nach` and gets off -> the ticks it took
fn mit_der_bahn(h: &mut Held<'_>, nach: &str) -> u64 {
    let t0 = h.s.takt;
    let da = h.s.ort();
    let offen = |s: &Spiel| s.leben.as_ref().is_some_and(|l| matches!(l.bahn.phase, Phase::Halt(n) if n > 150) && (l.bahn.gitter[0] >= 1.0 || l.bahn.gitter[1] >= 1.0));
    // (it may just have left: the next one comes)
    while !(offen(&h.s) && h.s.leben.as_ref().is_some_and(|l| weit(l.bahn.lage(l.bahn.s).pos, da) < 25.0)) {
        h.tick(&Eingabe::default());
        if h.s.takt > t0 + 15 * 3600 {
            h.fehlt(String::from("die Bahn kommt nicht"));
            return 0;
        }
    }
    let wo = |s: &Spiel, q: [f64; 2]| s.leben.as_ref().map_or(Vec3::ZERO, |l| l.bahn.lage(l.bahn.s).transform_point(Vec3::new(q[0], 0.0, q[1])));
    let (e, seite) = h.s.leben.as_ref().map_or((3.0, 1.0), |l| (0.5 * (l.bahn.masse.einstieg[0] + l.bahn.masse.einstieg[1]), if l.bahn.gitter[1] > 0.0 { -1.0 } else { 1.0 }));
    // the platform nearer to the figure, on the side whose gate is open
    let vorn = if weit(wo(&h.s, [seite * 2.0, e]), da) < weit(wo(&h.s, [seite * 2.0, -e]), da) { 1.0 } else { -1.0 };
    let gehen = |h: &mut Held<'_>, q: [f64; 2], nah: f64| {
        let mut n = 0;
        loop {
            let d = wo(&h.s, q) - h.s.ort();
            let l = physics::math::sqrt(d.x * d.x + d.z * d.z);
            if l < nah {
                return true;
            }
            n += 1;
            if n > 1200 {
                h.fehlt(format!("kommt nicht zu [{:.1}, {:.1}] des Wagens", q[0], q[1]));
                return false;
            }
            let soll = physics::math::atan2(-d.x, -d.z);
            h.tick(&Eingabe { vor: (l / 0.5).clamp(0.3, 1.0), blick_x: -game::camera::wrap_angle(soll - h.s.kamera.yaw), ..Eingabe::default() });
        }
    };
    // (round the car's end, when its open side is the far one)
    let hier = h.s.leben.as_ref().map_or(0.0, |l| l.bahn.lage(l.bahn.s).inverse_transform_point(da).x);
    if hier * seite < 0.0 {
        let halb = h.s.leben.as_ref().map_or(5.0, |l| l.bahn.masse.puffer.max(l.bahn.masse.halb));
        gehen(h, [-seite * 2.4, vorn * (halb + 1.2)], 0.4);
        gehen(h, [seite * 2.4, vorn * (halb + 1.2)], 0.4);
    }
    if !(gehen(h, [seite * 2.2, vorn * e], 0.2) && gehen(h, [0.0, vorn * (e + 0.1)], 0.12) && gehen(h, [0.0, vorn * 1.2], 0.12)) {
        return 0;
    }
    let an = |s: &Spiel| s.leben.as_ref().is_some_and(|l| l.bahn.an_bord(s.ort()));
    if !an(&h.s) {
        h.fehlt(String::from("nicht in der Bahn"));
    }
    let dort = |s: &Spiel| s.leben.as_ref().is_some_and(|l| l.bahn.linie.halte[l.bahn.ziel].name == nach) && offen(s);
    while !dort(&h.s) {
        h.tick(&Eingabe::default());
        if h.s.takt > t0 + 30 * 3600 {
            h.fehlt(format!("die Bahn fährt nicht nach {nach}"));
            return 0;
        }
    }
    let seite = h.s.leben.as_ref().map_or(1.0, |l| if l.bahn.gitter[1] > 0.0 { -1.0 } else { 1.0 });
    gehen(h, [0.0, vorn * (e + 0.1)], 0.12);
    gehen(h, [seite * 2.4, vorn * e], 0.2);
    if an(&h.s) {
        h.fehlt(String::from("nicht ausgestiegen"));
    }
    h.s.takt - t0
}

/// (--punkte "x,z;x,z;..": where somebody could stand) the ground's height at a point, whether a person fits there, how far the ways are
fn punkte(c: &mut Ctx, w: &Welt, s: &mut Spiel, liste: &str) {
    let mut grund = Boden::neu(w);
    let netz = s.leben.as_ref().map(|l| l.passanten.netz.clone());
    for q in liste.split(';') {
        let z: Vec<f64> = q.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let [x, z] = z[..] else { continue };
        let p = s.orte.gelaende.welt(Vec3::new(x, 0.6, z));
        grund.um(s, p);
        let b = boden(s, p);
        let p = Vec3::new(x, b.unwrap_or(p.y - 0.6), z);
        let ab = netz.as_ref().map_or(0.0, |n| am_weg(n, p).2);
        c.note(&format!("({x}, {z}): Boden {b:?}, frei {} / 0,6 m {}, Weg {ab:.2} m", frei(s, p, 0.3, EBENE_WELT | EBENE_TUER), frei(s, p, 0.6, EBENE_WELT | EBENE_TUER)));
    }
}

/// from the market on foot to everybody of the story in the town, through its people and across its streets
fn wege(c: &mut Ctx, w: &Welt) {
    let mut s = match spiel(w) {
        Ok(s) => s,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    s.am_markt();
    let mut h = Held::neu(s);
    h.geht = true;
    h.boden = Some(mitlaufen(w));
    h.warte(5);
    let mut liste = Vec::new();
    for name in ["wendt", "pfeiffer", "nische", "sommer", "wirt", "liesel", "hagedorn", "lindner"] {
        let t0 = h.s.takt;
        let Some((ort, gier)) = (if name == "nische" { h.s.kapitel.as_ref().and_then(|k| k.daten.ort("rathaus_kammer")).map(|o| (o.ort, o.gier)) } else { h.wo(name) }) else {
            c.check(false, || format!("Wege: {name} ist nicht da"));
            continue;
        };
        let (sn, cs) = physics::math::sincos(gier);
        h.hin(ort + Vec3::new(-sn * 1.3, 0.0, -cs * 1.3));
        let da = weit(h.s.ort(), ort);
        c.check(da < 1.7, || format!("Wege: {da:.1} m vor {name} ist Schluss, bei ({:.1}, {:.1})", h.s.ort().x, h.s.ort().z));
        liste.push(format!("{name} {} s", (h.s.takt - t0) / 60));
    }
    let (_, fehler) = h.ab();
    c.check(fehler.is_empty(), || format!("Wege: {}", fehler.join(" | ")));
    c.note(&format!("wege: {}", liste.join(", ")));
}

/// the ground that comes along with the figure
fn mitlaufen(w: &Welt) -> Box<dyn FnMut(&mut Spiel) + '_> {
    let mut b = Boden::neu(w);
    Box::new(move |s| {
        let p = s.ort();
        b.um(s, p);
    })
}

/// chapter one from the train to the first watch, by inputs alone
fn kapitel1(c: &mut Ctx, w: &Welt) -> Option<Spiel> {
    let mut s = match spiel(w) {
        Ok(s) => s,
        Err(e) => {
            c.check(false, || e);
            return None;
        }
    };
    s.ankommen();
    // nobody of the town stands in the story's people, whatever the player does meanwhile
    let mut nah = f64::INFINITY;
    let mut tief = 0u32;
    let mut dabei = |s: &Spiel| {
        let Some(k) = s.kapitel.as_ref() else { return };
        tief += u32::from(s.orte.gelaende.ueber(s.ort()) < -0.6);
        let Some(l) = s.leben.as_ref().filter(|_| s.takt % 10 == 0) else { return };
        for m in k.leute.iter().filter(|m| m.stelle.is_some()) {
            for p in l.passanten.leute.iter().filter(|p| p.nah && !matches!(p.tun, game2_core::passanten::Tun::Drin { .. })) {
                nah = nah.min(weit(m.ort, p.ort));
            }
        }
    };
    let mut h = Held::neu(s);
    h.geht = true;
    h.boden = Some(mitlaufen(w));
    h.dabei = Some(&mut dabei);
    h.film(true);
    let mut zeit: Vec<(&str, u64)> = alloc::vec![("Film übersprungen", h.s.takt)];
    h.reden("brandes", &[]);
    let bahnsteig = h.s.orte.gelaende.welt(Vec3::new(-707.5, 0.0, 4.6));
    h.hin(bahnsteig);
    zeit.push(("zu Brandes und zurück", h.s.takt));
    mit_der_bahn(&mut h, "Markt");
    zeit.push(("mit der Bahn zum Markt", h.s.takt));
    if !h.flag("markt.da") {
        h.fehlt(String::from("am Markt, aber die Geschichte weiß es nicht"));
    }
    h.reden("hagedorn", &["Wo ist mein", "So viel Geld"]);
    zeit.push(("Hagedorn", h.s.takt));
    h.in_die_werkstatt();
    zeit.push(("in der Werkstatt", h.s.takt));
    h.reden("lindner", &["Was ist es", "Geben Sie her"]);
    zeit.push(("Lindner", h.s.takt));
    h.in_die_werkstatt();
    h.reparieren();
    zeit.push(("die Uhr geht", h.s.takt));
    h.reden("lindner", &["Hier ist Ihre Uhr"]);
    h.warte(30);
    zeit.push(("zurückgebracht", h.s.takt));
    let kapitel = h.kapitel();
    let (s, fehler) = h.ab();
    c.check(fehler.is_empty(), || format!("Kapitel 1: {}", fehler.join(" | ")));
    c.check(kapitel == 1, || format!("Kapitel 1 ist nicht zu Ende: {kapitel}, {:?}", s.kapitel_ziel()));
    c.check(nah > 0.35, || format!("ein Passant steht {nah:.2} m von einem der Geschichte"));
    c.check(tief == 0, || format!("{tief} Takte unter dem Boden"));
    let mut vor = 0;
    let liste: Vec<String> = zeit
        .iter()
        .map(|(n, t)| {
            let d = t - vor;
            vor = *t;
            format!("{n} {} s", d / 60)
        })
        .collect();
    c.note(&format!("kapitel1: {}; der nächste Passant an den Leuten der Geschichte {nah:.2} m", liste.join(", ")));
    Some(s)
}

/// the first customers in person, in the town's life: nobody stuck, nobody through the wall or through another
fn besuch(c: &mut Ctx, w: &Welt, s: Spiel) {
    let (mut wand, mut nah, mut hoch, mut takte, mut wo) = (0u32, f64::INFINITY, 0.0f64, 0u32, Vec3::ZERO);
    let mut dabei = |s: &Spiel| {
        let Some(g) = s.kapitel.as_ref().and_then(|k| k.gast).filter(|g| !matches!(g.phase, Gastphase::Steht)) else { return };
        takte += 1;
        if !frei(s, g.ort, 0.2, EBENE_WELT) {
            wand += 1;
            wo = g.ort;
        }
        hoch = hoch.max(boden(s, g.ort).map_or(9.0, |b| (b - g.ort.y).abs()));
        if let Some(l) = s.leben.as_ref() {
            nah = nah.min(l.sammlung.hindernisse.iter().filter(|h| h.art == Art::Passant && h.nr < game2_core::kapitel::NR_LEUTE).map(|h| weit(h.ort, g.ort)).fold(f64::INFINITY, f64::min));
        }
    };
    let mut h = Held::neu(s);
    h.geht = true;
    h.boden = Some(mitlaufen(w));
    h.dabei = Some(&mut dabei);
    h.kunde(&["Hat er gesagt", "Ihre Uhr"]);
    h.kunde(&["Für die Uhr im", "Ihre Spieluhr"]);
    let (s, fehler) = h.ab();
    c.check(fehler.is_empty(), || format!("Besuch: {}", fehler.join(" | ")));
    im_weg(c, w, s);
    c.check(wand == 0, || format!("Besuch: {wand} Takte in einer Wand, zuletzt bei ({:.2}, {:.2})", wo.x, wo.z));
    c.check(hoch < 0.12, || format!("Besuch: {hoch:.2} m über oder unter dem Boden"));
    c.check(nah > 0.35, || format!("Besuch: {nah:.2} m an einem Passanten"));
    c.note(&format!("besuch: zwei Kunden, {} s unterwegs, höchstens {:.0} mm vom Boden, der nächste Passant {nah:.2} m", takte / 60, hoch * 1000.0));
}

/// the player stands in the customer's way in the workshop: he goes round him; between counter and window there is no room, there he says so and waits
fn im_weg(c: &mut Ctx, w: &Welt, mut s: Spiel) {
    let mut boden = mitlaufen(w);
    let ws = s.orte.werkstatt.clone();
    let mut hin = |s: &mut Spiel, x: f64, z: f64| {
        s.figur = physics::CharacterState::new(ws.welt(Vec3::new(x, 0.29, z)));
        s.kamera_setzen();
        boden(s);
    };
    let mut wie = Vec::new();
    for (x, z, eng) in [(3.7, -1.6, false), (4.15, -2.1, false), (4.7, -1.9, false), (4.15, -0.9, false), (3.2, -1.75, true)] {
        hin(&mut s, x, z);
        if let Some(k) = s.kapitel.as_mut() {
            k.gast = None;
        }
        s.story.state.flags.remove("kunde.holt");
        if let Some(b) = s.werkbank.as_mut() {
            b.laden = Laden::Regal(0);
        }
        let (mut da, mut sagt) = (None, false);
        for t in 0..3600 {
            s.tick(&Eingabe::default());
            sagt |= s.meldung.as_ref().is_some_and(|m| m.text.contains("möchte gern vorbei"));
            if sagt && eng {
                hin(&mut s, 6.0, -3.0);
            }
            if s.kapitel.as_ref().and_then(|k| k.gast).is_some_and(|g| g.phase == Gastphase::Steht) {
                da = Some(t / 60);
                break;
            }
        }
        c.check(da.is_some(), || format!("der Kunde kommt nicht an die Theke, wenn man bei ({x}, {z}) steht: {:?}", s.kapitel.as_ref().and_then(|k| k.gast)));
        c.check(sagt == eng, || format!("bei ({x}, {z}): „möchte gern vorbei“ {sagt} statt {eng}"));
        wie.push(format!("{} s", da.unwrap_or(0)));
    }
    c.note(&format!("im Weg: der Kunde steht an der Theke nach {} (zuletzt vor der Theke erst, als man Platz macht)", wie.join(", ")));
}

pub fn run(c: &mut Ctx) {
    let Some(dir) = crate::arg("--welt").filter(|d| plat::file_exists(&format!("{d}/welt/nah/world.pack")) == 1 && d.contains("stadt")).or_else(crate::welt::stadt) else {
        return c.skip("die Geschichte in der ganzen Stadt: nicht gebacken (welt.py --stadt)");
    };
    let w = match Welt::laden(&dir) {
        Ok(w) => w,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    // (--teil NAME: one of them alone)
    let teil = crate::arg("--teil");
    let an = |n: &str| teil.as_deref().is_none_or(|t| t == n);
    match spiel(&w) {
        Ok(mut s) => {
            if let Some(p) = crate::arg("--punkte") {
                return punkte(c, &w, &mut s, &p);
            }
            if an("orte") {
                orte(c, &w, &mut s);
            }
        }
        Err(e) => {
            c.check(false, || e);
        }
    }
    if an("film") {
        film(c, &w);
    }
    if an("wege") {
        wege(c, &w);
    }
    if an("kapitel1") || an("besuch") {
        if let Some(s) = kapitel1(c, &w).filter(|_| !c.quick) {
            besuch(c, &w, s);
        }
    }
}
