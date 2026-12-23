// t_schloss -- (wave 5 part 2) game2 --test schloss --welt build/game2-stadt: castle Hohenkalm, played by the core's input alone
//
//   daten    content/spiel/schloss_orte.jfs: read, its doors move as they should (shut, open, where the flags want them after a load),
//            the pendulum comes to rest after a push, the dials show ten past four until the clock goes, then the time
//   summe    ten seconds of the doors and the clock without a world: a checksum, the same on every system (also in --sums)
// and in the baked town (--welt, or --schloss DIR for these alone; skipped without the whole town):
//   orte     every named place has its floor and room for the figure; the cutscene's camera has the room it needs
//   weg      from the tram's last stop up the steps; the gate is shut and holds; it opens; through the court, up 112 steps, past the
//            chair on the 90th, through the hidden door into the workshop, back down to the stop; into the steward's room
//   wagen    the uncle's car from the forecourt up the ramp, round the court and down again; the same way has room for a cab
//   fallen   from the terrace, the steps, the ramp, the garden and the court the figure runs and jumps outward in every direction:
//            nowhere does it fall farther than from a wall it could climb
// and at Gut Lindenhof (group "gut", in the same town, or --gut DIR): the car comes from the road through the gate, drives
// round the linden and out again; the figure walks to every building and up the steps to the house

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::ablauf::{Schritt, Spieler, Summe};
use game2_core::inhalt::Inhalt;
use game2_core::orte::{Ort, Orte};
use game2_core::schloss::{pendel_stoss, Daten};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use game2_core::welt::{Zellkoerper, EBENE_AUTO, EBENE_LEUTE, EBENE_TUER, EBENE_WELT};
use physics::math::{atan2, sincos, sqrt};
use physics::{CharacterInput, CharacterState, Filter, Iso, Quat, Shape, Vec3};

use crate::luft::Tageszeit;
use crate::Ctx;

/// a new game whose figure starts at a place of the castle (its frame), the uncle's car at another
fn spiel_bei(d: &Arc<Daten>, start: Ort, wagen: Ort) -> Result<Spiel, String> {
    let mut o = Orte::eingebaut()?;
    o.start = start;
    o.auto = wagen;
    let mut s = Spiel::neu(Arc::new(o), Arc::new(Inhalt::eingebaut()?), &[]);
    s.schloss_dazu(d.clone());
    Ok(s)
}

/// a point of the castle's frame in the town
fn p(d: &Daten, x: f64, y: f64, z: f64) -> Vec3 {
    d.bezug.transform_point(Vec3::new(x, y, z))
}

/// a point of the town in the castle's frame
fn rein(d: &Daten, q: Vec3) -> Vec3 {
    d.bezug.rot.conjugate().rotate(q - d.bezug.pos)
}

/// what stands round the figure: at four heights, in eight directions, how far a ray goes (for the messages)
fn ringsum(s: &Spiel) -> String {
    rundum(s, s.ort())
}

fn rundum(s: &Spiel, ort: Vec3) -> String {
    let mut z = String::new();
    // the nearest of 32 directions at every tenth of a metre
    let mut nah = (f64::INFINITY, 0.0, 0);
    for h in 1..19 {
        for k in 0..32 {
            let (sn, cs) = sincos(k as f64 * core::f64::consts::TAU / 32.0);
            if let Some((_, t)) = s.sim.world().ray_cast(ort + Vec3::new(0.0, 0.1 * h as f64, 0.0), Vec3::new(sn, 0.0, cs), 3.0, &Filter::mask(ALLES)) {
                if t.t < nah.0 && h > 1 {
                    nah = (t.t, 0.1 * h as f64, k * 360 / 32);
                }
            }
        }
    }
    z += &format!(" am nächsten {:.2} m bei {:.1} m Höhe, {} Grad;", nah.0, nah.1, nah.2);
    for h in [0.1, 0.4, 1.0, 1.7] {
        z += &format!(" {h}:");
        for k in 0..8 {
            let (sn, cs) = sincos(k as f64 * core::f64::consts::FRAC_PI_4);
            let t = s.sim.world().ray_cast(ort + Vec3::new(0.0, h, 0.0), Vec3::new(sn, 0.0, cs), 3.0, &Filter::mask(EBENE_WELT | EBENE_TUER)).map(|(_, h)| h.t);
            z += &t.map_or(String::from(" -"), |t| format!(" {t:.2}"));
        }
    }
    z
}

fn flag(s: &mut Spiel, name: &str) {
    s.story.state.flags.insert(String::from(name));
}

/// ten seconds of the doors and the clock, without a world: the checksum
pub fn summe() -> Result<Summe, String> {
    let d = Arc::new(Daten::eingebaut()?);
    let mut s = spiel_bei(&d, d.ort("schloss_tor").ok_or("schloss_tor")?, d.ort("vorhof").ok_or("vorhof")?)?;
    let mut sum = Summe::default();
    for t in 0..600u32 {
        match t {
            30 => flag(&mut s, "thiele.auftrag"),
            90 => flag(&mut s, "turmuhr.pendel"),
            400 => flag(&mut s, "turmuhr.heil"),
            450 => flag(&mut s, "onkel.gefunden"),
            500 => flag(&mut s, "tuch.ab"),
            _ => {}
        }
        s.tick(&Eingabe::default());
        if let Some(h) = &s.schloss {
            h.summe(&mut sum);
        }
    }
    Ok(sum)
}

fn daten(c: &mut Ctx) -> Option<Arc<Daten>> {
    let d = match Daten::eingebaut() {
        Ok(d) => Arc::new(d),
        Err(e) => {
            c.check(false, || e);
            return None;
        }
    };
    let ort = d.bezug.pos.to_array();
    c.check(ort == crate::schloss_bilder::ORT, || format!("schloss_orte.jfs legt das Schloss nach {ort:?}, schloss_bilder.rs nach {:?}", crate::schloss_bilder::ORT));
    for n in ["schloss_tor", "schloss_hof", "turm_uhr", "turm_wand", "turm_werkstatt"] {
        c.check(d.ort(n).is_some(), || format!("schloss_orte.jfs: {n} fehlt"));
    }
    for (was, src) in [("ohne Namen", "let bezug = {ort: [0.0, 0.0, 0.0], dreh: 0.0}"), ("kein Skript", "let bezug = 3 +")] {
        c.check(Daten::lesen(src).is_err(), || format!("{was}: genommen"));
    }
    // the pendulum: it starts and ends at rest, never farther than its push, and stands still after the third swing
    let mut weit = 0.0f64;
    for k in 0..900 {
        weit = weit.max(pendel_stoss(k as f64 * DT).abs());
    }
    c.check(pendel_stoss(0.0) == 0.0 && pendel_stoss(8.0) == 0.0 && weit > 0.05 && weit < 0.1, || format!("das Pendel: {} am Anfang, {} am Ende, {weit} weit", pendel_stoss(0.0), pendel_stoss(8.0)));
    // the doors and the clock follow the flags
    let mut s = match spiel_bei(&d, d.orte[0].1, d.orte[1].1) {
        Ok(s) => s,
        Err(e) => {
            c.check(false, || e);
            return None;
        }
    };
    let warte = |s: &mut Spiel, n: u32| {
        for _ in 0..n {
            s.tick(&Eingabe::default());
        }
    };
    let auf = |s: &Spiel| s.schloss.as_ref().map(|h| h.auf.clone()).unwrap_or_default();
    warte(&mut s, 10);
    c.check(auf(&s) == [0.0, 0.0, 0.0], || format!("ohne Zeichen offen: {:?}", auf(&s)));
    flag(&mut s, "thiele.auftrag");
    warte(&mut s, 60);
    c.check(auf(&s)[0] > 0.1 && auf(&s)[0] < 0.9 && auf(&s)[2] == 0.0, || format!("das Tor nach einer Sekunde: {:?}", auf(&s)));
    warte(&mut s, 180);
    c.check(auf(&s) == [1.0, 1.0, 0.0], || format!("das Tor nach vier Sekunden: {:?}", auf(&s)));
    let steht = |s: &Spiel| crate::schloss_zeigen::Stand::von(s);
    c.check(steht(&s).gang.is_none() && steht(&s).tuch, || String::from("die Uhr geht, das Tuch ist weg"));
    flag(&mut s, "turmuhr.heil");
    flag(&mut s, "tuch.ab");
    warte(&mut s, 600);
    let g = steht(&s);
    c.check(g.gang.is_some_and(|x| x > 9.0) && !g.tuch, || format!("die Uhr geht nicht: {g:?}"));
    let z = crate::schloss_zeigen::stadtzeit(Tageszeit::Morgen, 3600.0 * 3.0);
    c.check((z - (9.0 * 60.0 + 15.0)).abs() < 1e-9, || format!("die Zeit der Stadt am Morgen nach drei Minuten: {z}"));
    // a game loaded with the flags set: everything stands open at the first tick
    let mut t = match spiel_bei(&d, d.orte[0].1, d.orte[1].1) {
        Ok(s) => s,
        Err(_) => return None,
    };
    flag(&mut t, "thiele.auftrag");
    flag(&mut t, "onkel.gefunden");
    flag(&mut t, "turmuhr.pendel");
    warte(&mut t, 1);
    c.check(auf(&t) == [1.0, 1.0, 1.0] && t.schloss.as_ref().is_some_and(|h| h.pendel == 0.0), || format!("nach dem Laden: {:?}", auf(&t)));
    // an older game loaded into this one: its gate is shut again, and its pendulum swings when it is pushed there
    let mut alt = match spiel_bei(&d, d.orte[0].1, d.orte[1].1) {
        Ok(s) => s,
        Err(_) => return None,
    };
    let stand = game2_core::speicher::speichern(&alt);
    flag(&mut alt, "thiele.auftrag");
    flag(&mut alt, "turmuhr.pendel");
    warte(&mut alt, 900);
    let vorher = auf(&alt);
    let geladen = game2_core::speicher::laden(&mut alt, &stand);
    warte(&mut alt, 1);
    c.check(geladen.is_ok() && vorher == [1.0, 1.0, 0.0] && auf(&alt) == [0.0, 0.0, 0.0], || format!("ein älterer Stand geladen: {geladen:?}, die Türen {vorher:?} und danach {:?}", auf(&alt)));
    flag(&mut alt, "turmuhr.pendel");
    let mut schwung = 0.0f64;
    for _ in 0..120 {
        warte(&mut alt, 1);
        schwung = schwung.max(alt.schloss.as_ref().map_or(0.0, |h| h.pendel.abs()));
    }
    c.check(schwung > 0.05, || format!("nach dem Laden schwingt das Pendel nicht mehr, wenn man es anstößt: {schwung}"));
    match summe() {
        Ok(s) => {
            let zwei = summe().map(|x| x.h);
            c.check(zwei == Ok(s.h), || String::from("zwei Läufe, zwei Summen"));
            c.note(&format!("schloss={:016x} values={}", s.h, s.n));
        }
        Err(e) => {
            c.check(false, || e);
        }
    }
    Some(d)
}

/// the line of --sums
pub fn sums() -> String {
    match summe() {
        Ok(s) => format!("game2 sums schloss={:016x} values={}\n", s.h, s.n),
        Err(e) => format!("game2: schloss: {e}\n"),
    }
}

struct Burg {
    d: Arc<Daten>,
    welt: crate::welt::Welt,
}

impl Burg {
    fn spiel(&self, start: Ort, wagen: Ort) -> Result<Spiel, String> {
        let mut s = spiel_bei(&self.d, start, wagen)?;
        let mut zk = Zellkoerper::neu();
        for x in &self.welt.koll.cells {
            let q = format!("{}/{}", self.welt.ordner("koll"), game::cellfile::cell_path(x.id));
            let b = plat::read_file(&q).ok_or_else(|| format!("{q} fehlt"))?;
            let z = <game::cells::Cell as game::Asset>::decode(&b, &mut |_| None).map_err(|e| format!("{q}: {e}"))?;
            zk.zeigen(x.id, &z.bodies, &mut s.sim);
        }
        // (the meadows round the estate are the valley's)
        self.welt.raender(&mut s.sim, &s.orte);
        Ok(s)
    }
}

const ALLES: u32 = EBENE_WELT | EBENE_TUER | EBENE_LEUTE | EBENE_AUTO;

fn orte(c: &mut Ctx, b: &Burg) -> Result<(), String> {
    let d = &b.d;
    let weit = Ort { ort: p(d, -20.0, -5.4, 80.0), gier: 0.0 };
    let mut s = b.spiel(d.ort("vorhof").ok_or("vorhof")?, weit)?;
    for f in ["thiele.auftrag", "onkel.gefunden"] {
        flag(&mut s, f);
    }
    s.tick(&Eingabe::default());
    s.tick(&Eingabe::default());
    let f = Filter::mask(EBENE_WELT);
    for (n, _) in &d.orte {
        let Some(o) = d.ort(n) else { continue };
        let boden = s.sim.world().ray_cast(o.ort + Vec3::new(0.0, 0.6, 0.0), Vec3::new(0.0, -1.0, 0.0), 2.0, &f).map(|(_, h)| h.point.y - o.ort.y);
        // (in the chair nobody stands: the ray meets its seat)
        let soll = if n == "turm_werkstatt" { 0.482 } else { 0.0 };
        c.check(boden.is_some_and(|y| (y - soll).abs() < 0.03), || format!("{n}: der Boden liegt {boden:?} m daneben"));
        if n == "turm_werkstatt" {
            continue;
        }
        // (on a flight of steps the capsule's round foot stands on the edges of two)
        let st = CharacterState::new(o.ort + Vec3::new(0.0, if n == "stufe_90" { 0.18 } else { 0.03 }, 0.0));
        let mut im = Vec::new();
        s.sim.world().overlap(&s.ctl.capsule(false), &s.ctl.capsule_iso(&st), &Filter::mask(ALLES), &mut im);
        c.check(im.is_empty(), || format!("{n}: hier steht schon etwas; ringsum{}", rundum(&s, o.ort)));
    }
    // the cutscene's camera, seen from the chair (it looks along +z, its left is +x): 0.6 m left to 2.6 m right, up to 4.4 m before it,
    // from the knee to 1.8 m
    let mut zu = Vec::new();
    for i in 0..=8 {
        for k in 0..=8 {
            for h in [0.9, 1.35, 1.8] {
                let q = p(d, -23.0 + 0.6 - 3.2 * i as f64 / 8.0, 20.03 + h, 5.6 + 0.9 + 3.5 * k as f64 / 8.0);
                let mut im = Vec::new();
                s.sim.world().overlap(&Shape::sphere(0.12), &Iso::at(q), &Filter::mask(ALLES), &mut im);
                if !im.is_empty() {
                    zu.push((i, k, h));
                }
            }
        }
    }
    c.check(zu.is_empty(), || format!("der Platz der Kamera ist an {} Stellen verstellt, zuerst {:?}", zu.len(), &zu[..zu.len().min(6)]));
    Ok(())
}

/// the ways of the figure, in the castle's frame: up from the stop to the gate; the stair; into the workshop
fn hinauf() -> Vec<(f64, f64, f64)> {
    alloc::vec![(-49.0, -6.0, 76.0), (-42.0, -6.0, 40.0), (-41.0, -6.0, 32.9), (-33.0, -3.0, 32.9), (-25.4, 0.0, 32.9), (-24.6, 0.0, 28.0), (-14.0, 0.0, 26.0), (-10.9, 0.0, 23.6)]
}
fn treppe() -> Vec<(f64, f64, f64)> {
    let mut w = Vec::new();
    // (step k from 4.5 k degrees on, its top at 0.15 + 0.1775 (k + 1); on the 112th one is up)
    let mut k = 1;
    while k < 112 {
        let (s, c) = sincos((4.5 * (k as f64 + 0.5)).to_radians());
        w.push((-23.0 + 3.66 * c, 0.15 + 0.1775 * (k as f64 + 1.0), 15.5 + 3.66 * s));
        k += 4;
    }
    w
}
fn oben() -> Vec<(f64, f64, f64)> {
    alloc::vec![(-26.4, 20.03, 16.7), (-26.2, 20.03, 15.2), (-25.2, 20.03, 13.6), (-23.9, 20.03, 12.9), (-22.97, 20.03, 12.75)]
}

fn gehe(d: &Daten, w: &[(f64, f64, f64)], laufen: bool) -> Vec<Schritt> {
    w.iter().map(|q| Schritt::Gehe { ziel: p(d, q.0, q.1, q.2), laufen, nah: 0.35 }).collect()
}

/// a play of these steps: (its first failure, ticks)
fn spiele(s: &mut Spiel, schritte: Vec<Schritt>) -> (Option<String>, u64) {
    let mut sp = Spieler::neu(schritte);
    let t0 = s.takt;
    while !sp.fertig() {
        let e = sp.eingabe(s);
        s.tick(&e);
    }
    (sp.fehler.map(|f| format!("{f}; ringsum (Süden, dann gegen die Uhr){}", ringsum(s))), s.takt - t0)
}

fn weg(c: &mut Ctx, b: &Burg) -> Result<(), String> {
    let d = &b.d;
    let weit = Ort { ort: p(d, -20.0, -5.4, 80.0), gier: 0.0 };
    let mut s = b.spiel(Ort { ort: p(d, -50.0, -5.95, 79.0), gier: 0.0 }, weit)?;
    let dort = |s: &Spiel, q: (f64, f64, f64), nah: f64| {
        let z = p(d, q.0, q.1, q.2);
        let f = s.ort();
        (f.x - z.x).abs() < nah && (f.y - z.y).abs() < 0.25 && (f.z - z.z).abs() < nah
    };
    let (e, t) = spiele(&mut s, gehe(d, &hinauf(), true));
    c.check(e.is_none() && dort(&s, (-10.9, 0.0, 23.6), 0.6), || format!("von der Haltestelle ans Tor: {:?} {:?}", e, s.ort()));
    c.note(&format!("von der Haltestelle ans Tor im Laufschritt: {:.0} s", t as f64 * DT));
    // the gate is shut: ten seconds against it
    let vorher = s.ort();
    for _ in 0..600 {
        let e = Eingabe { vor: 1.0, laufen: true, ..Eingabe::default() };
        s.kamera.yaw = 0.0;
        s.tick(&e);
    }
    c.check(rein(d, s.ort()).z > 20.0, || format!("durch das geschlossene Tor: {:?} -> {:?}", vorher, s.ort()));
    flag(&mut s, "thiele.auftrag");
    let hof = [(-10.9, 0.0, 22.4), (-10.9, 0.0, 12.0), (-15.9, 0.0, 12.2), (-19.3, 0.15, 13.8), (-19.6, 0.15, 15.2)];
    let mut w = gehe(d, &hof[..1], false);
    w.push(Schritt::Warte(200));
    w.extend(gehe(d, &hof[1..], true));
    let (e, _) = spiele(&mut s, w);
    c.check(e.is_none(), || format!("durch das Tor in den Bergfried: {e:?}"));
    let (e, t) = spiele(&mut s, gehe(d, &treppe(), false));
    c.check(e.is_none() && (s.ort().y - (d.bezug.pos.y + 20.03)).abs() < 0.4, || format!("die Treppe hinauf: {e:?} {:?}", s.ort()));
    c.note(&format!("die Treppe hinauf: {:.0} s", t as f64 * DT));
    let (e, _) = spiele(&mut s, gehe(d, &oben(), false));
    c.check(e.is_none() && dort(&s, (-22.97, 20.03, 12.75), 0.5), || format!("in die Uhrkammer: {e:?} {:?}", s.ort()));
    // the hidden door is shut
    for _ in 0..240 {
        s.kamera.yaw = 0.0;
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
    }
    c.check(rein(d, s.ort()).z > 11.9, || format!("durch die Bretterwand: {:?}", s.ort()));
    flag(&mut s, "onkel.gefunden");
    let hinein = [(-22.97, 20.03, 12.5), (-22.97, 20.03, 10.6), (-23.0, 20.03, 8.0), (-23.9, 20.03, 6.4), (-23.0, 20.03, 8.6), (-22.97, 20.03, 10.6), (-22.97, 20.03, 12.9)];
    let mut w = alloc::vec![Schritt::Warte(130)];
    w.extend(gehe(d, &hinein, false));
    let (e, _) = spiele(&mut s, w);
    c.check(e.is_none(), || format!("in die Werkstatt und zurück: {e:?}"));
    // and all the way back
    let mut zurueck: Vec<(f64, f64, f64)> = oben();
    zurueck.reverse();
    let mut t = treppe();
    t.reverse();
    zurueck.extend(t);
    zurueck.extend([(-19.6, 0.15, 15.2), (-19.3, 0.15, 13.8), (-15.9, 0.0, 12.2), (-10.9, 0.0, 12.0), (-10.9, 0.0, 22.4)]);
    let mut h = hinauf();
    h.reverse();
    zurueck.extend(h);
    let (e, t) = spiele(&mut s, gehe(d, &zurueck, true));
    c.check(e.is_none() && dort(&s, (-49.0, -6.0, 76.0), 0.8), || format!("zurück zur Haltestelle: {e:?} {:?}", s.ort()));
    c.note(&format!("aus der Uhrkammer zurück zur Haltestelle: {:.0} s", t as f64 * DT));
    // the steward's room from the passage, round its table, out again; the garden through the west door; the well
    let mut s = b.spiel(Ort { ort: p(d, -10.9, 0.02, 12.0), gier: 0.0 }, weit)?;
    flag(&mut s, "thiele.auftrag");
    let runde = [(-10.9, 0.0, 16.9), (-9.6, 0.16, 16.9), (-7.4, 0.16, 16.9), (-6.0, 0.16, 17.9), (-7.4, 0.16, 16.9), (-9.6, 0.16, 16.9), (-10.9, 0.0, 16.9), (-10.9, 0.0, 10.0), (2.0, 0.0, 14.6), (2.0, 0.0, 9.0), (-5.5, 0.0, -5.6)];
    let (e, _) = spiele(&mut s, gehe(d, &runde, false));
    c.check(e.is_none(), || format!("ins Zimmer des Verwalters, zum Brunnen und vor das Portal: {e:?}"));
    Ok(())
}

/// the car's way: up from the forecourt, round the court, out again and down
const HIN: [(f64, f64); 29] = [
    (-34.0, 42.0), (-31.0, 38.2), (-28.0, 36.7), (-16.0, 36.7), (0.0, 36.7), (15.5, 36.7), (18.53, 35.89), (20.74, 33.68), (21.55, 30.65), (20.74, 27.63), (18.53, 25.41), (15.5, 24.6), (0.0, 24.6), (-4.0, 25.6), (-7.4, 25.6), (-9.8, 23.8),
    (-10.9, 21.0), (-10.9, 16.0), (-10.3, 12.0), (-7.0, 8.0), (-1.0, 5.5), (2.6, 1.8), (2.0, -2.4), (-2.4, -4.4), (-7.4, -3.2), (-10.4, 0.6), (-10.9, 6.0), (-10.9, 14.0), (-10.9, 21.0),
];

/// the car in which the figure sits follows a line: (the point it came to, how far it was beside the line, the highest it was, seconds)
fn fahre(s: &mut Spiel, bahn: &[Vec3]) -> (usize, f64, f64, f64) {
    let (mut i, mut still, mut ab, mut hoch) = (0usize, 0u32, 0.0f64, f64::NEG_INFINITY);
    let t0 = s.takt;
    while i < bahn.len() && s.takt - t0 < 60 * 400 {
        let f = s.auto_lage();
        let v = f.rot.rotate(Vec3::new(0.0, 0.0, -1.0));
        let z = bahn[i];
        let (dx, dz) = (z.x - f.pos.x, z.z - f.pos.z);
        let l = sqrt(dx * dx + dz * dz);
        if l < 2.6 || (l < 5.0 && dx * v.x + dz * v.z < 0.0) {
            i += 1;
            continue;
        }
        // (how far beside the line from the last point to this one)
        if i > 0 {
            let a = bahn[i - 1];
            let (lx, lz) = (z.x - a.x, z.z - a.z);
            ab = ab.max(((f.pos.x - a.x) * lz - (f.pos.z - a.z) * lx).abs() / sqrt(lx * lx + lz * lz).max(1e-6));
        }
        let mut w = atan2(-dx, -dz) - atan2(-v.x, -v.z);
        while w > core::f64::consts::PI {
            w -= core::f64::consts::TAU;
        }
        while w < -core::f64::consts::PI {
            w += core::f64::consts::TAU;
        }
        let e = Eingabe { vor: ((2.6 - s.auto_tempo()) * 0.7).clamp(-0.6, 1.0), seite: (-2.4 * w).clamp(-1.0, 1.0), ..Eingabe::default() };
        s.tick(&e);
        hoch = hoch.max(s.auto_lage().pos.y);
        still = if s.auto_tempo().abs() < 0.15 { still + 1 } else { 0 };
        if still > 300 {
            break;
        }
    }
    (i, ab, hoch, (s.takt - t0) as f64 * DT)
}

fn wagen(c: &mut Ctx, b: &Burg) -> Result<(), String> {
    let d = &b.d;
    let mut bahn: Vec<Vec3> = HIN.iter().map(|q| p(d, q.0, 0.0, q.1)).collect();
    // (down again: the same way backwards from the gate)
    bahn.extend(HIN[..16].iter().rev().map(|q| p(d, q.0, 0.0, q.1)));
    let start = Ort { ort: p(d, -37.5, -5.95, 46.8), gier: atan2(-3.5, 4.8) };
    let mut s = b.spiel(Ort { ort: p(d, -44.0, -5.95, 52.0), gier: 0.0 }, start)?;
    flag(&mut s, "thiele.auftrag");
    for _ in 0..60 {
        s.tick(&Eingabe::default());
    }
    s.benutzen("auto");
    c.check(s.modus == Modus::ImAuto, || String::from("nicht im Wagen"));
    let (i, ab, hoch, t) = fahre(&mut s, &bahn);
    let hoch = hoch - d.bezug.pos.y;
    let e = rein(d, s.auto_lage().pos);
    c.check(i == bahn.len() && e.y < -4.5, || format!("der Wagen kommt bis zum Punkt {i} von {}, steht bei ({:.1}, {:.1}, {:.1}), Lage {:?}", bahn.len(), e.x, e.y, e.z, s.auto_lage().rot));
    c.check(hoch > -0.3 && hoch < 1.2, || format!("der Wagen war höchstens bei {hoch:.2} m"));
    c.note(&format!("hinauf, im Hof herum und hinunter: {:.0} s, höchstens {ab:.1} m neben der Linie", t));
    // a cab on the same way: a body as wide as it (1.7 m) and as high as its driver's hat, every 20 cm of the line, meets nothing
    let f = Filter::mask(EBENE_WELT | EBENE_TUER);
    let (mut eng, mut n) = (Vec::new(), 0u32);
    for w in HIN.windows(2) {
        let (a, z) = (p(d, w[0].0, 0.0, w[0].1), p(d, w[1].0, 0.0, w[1].1));
        let l = sqrt((z.x - a.x) * (z.x - a.x) + (z.z - a.z) * (z.z - a.z));
        let q = Quat::from_axis_angle(Vec3::Y, atan2(-(z.x - a.x), -(z.z - a.z)));
        let mut t = 0.0;
        while t < l {
            let m = a + (z - a) * (t / l);
            t += 0.2;
            let Some((_, h)) = s.sim.world().ray_cast(Vec3::new(m.x, d.bezug.pos.y + 2.4, m.z), Vec3::new(0.0, -1.0, 0.0), 12.0, &f) else {
                eng.push((w[0], String::from("kein Boden")));
                continue;
            };
            n += 1;
            let mut im = Vec::new();
            s.sim.world().overlap(&Shape::cuboid(Vec3::new(0.85, 1.0, 0.6)), &Iso::new(h.point + Vec3::new(0.0, 1.55, 0.0), q), &f, &mut im);
            if !im.is_empty() {
                eng.push((w[0], format!("bei {:?}", rein(d, m))));
            }
        }
    }
    c.check(eng.is_empty(), || format!("für eine Droschke zu eng an {} von {n} Stellen, zuerst {:?}", eng.len(), &eng[..eng.len().min(5)]));
    Ok(())
}

fn fallen(c: &mut Ctx, b: &Burg) -> Result<(), String> {
    let d = &b.d;
    let weit = Ort { ort: p(d, -20.0, -5.4, 80.0), gier: 0.0 };
    let mut s = b.spiel(d.ort("schloss_tor").ok_or("schloss_tor")?, weit)?;
    flag(&mut s, "thiele.auftrag");
    s.tick(&Eingabe::default());
    s.tick(&Eingabe::default());
    let filter = Filter::mask(ALLES);
    let von: [(&str, f64, f64, f64); 17] = [
        ("Terrasse", -36.0, 0.0, 25.0), ("Terrasse", -24.0, 0.0, 28.0), ("Terrasse", -10.9, 0.0, 27.0), ("Terrasse", -3.0, 0.0, 26.0), ("Treppe", -26.0, 0.0, 32.9), ("Treppe", -29.5, -1.5, 32.9),
        ("Treppe", -32.7, -3.0, 32.9), ("Rampe", 6.0, -1.8, 24.6), ("Rampe", 18.0, -3.0, 30.6), ("Rampe", 4.0, -4.0, 36.7), ("Hof", -10.9, 0.0, 6.0), ("Hof", 2.0, 0.0, 10.0), ("Garten", -34.0, 0.0, 0.0),
        ("Garten", -34.0, 0.0, -30.0), ("Garten", 0.0, 0.0, -32.0), ("Garten", 32.0, 0.0, -30.0), ("Garten", 32.0, 0.0, 10.0),
    ];
    let (mut n, mut tief) = (0u32, Vec::new());
    for (name, x, y, z) in von {
        let a = p(d, x, y, z);
        let Some((_, h)) = s.sim.world().ray_cast(a + Vec3::new(0.0, 1.8, 0.0), Vec3::new(0.0, -1.0, 0.0), 4.0, &Filter::mask(EBENE_WELT)) else {
            c.check(false, || format!("{name} ({x}, {z}): kein Boden"));
            continue;
        };
        for k in 0..24 {
            let (sn, cs) = sincos(k as f64 * core::f64::consts::TAU / 24.0);
            let mut st = CharacterState::new(h.point + Vec3::new(0.0, 0.02, 0.0));
            // (the height it left the ground at; how far it came down)
            let mut stand = st.position;
            let mut weg: Vec<Vec3> = Vec::new();
            for t in 0..360u32 {
                st = s.ctl.step(&st, s.sim.world(), &filter, &CharacterInput { wish: Vec3::new(sn, 0.0, cs), run: true, jump: t % 45 == 30 && st.grounded, crouch: false }, DT).0;
                if st.grounded {
                    // (who jumps down the flight of steps lands on it)
                    let (von, nach) = (rein(d, stand), rein(d, st.position));
                    let treppe = |q: Vec3| q.x > -45.0 && q.x < -24.0 && q.z > 31.4 && q.z < 34.4;
                    if weg.last().is_none_or(|w| (w.y - nach.y).abs() > 0.05) {
                        weg.push(nach);
                    }
                    // (from its lowest steps he may leap past its foot onto the forecourt)
                    if von.y - nach.y > if treppe(von) { 1.5 } else { 1.3 } && !(treppe(von) && treppe(nach)) {
                        tief.push(format!("{name} Richtung {k}: von ({:.1}, {:.1}, {:.1}) nach ({:.1}, {:.1}, {:.1}), davor {:?}", von.x, von.y, von.z, nach.x, nach.y, nach.z, weg.iter().rev().skip(1).take(5).map(|q| format!("{:.2} {:.2} {:.2}", q.x, q.y, q.z)).collect::<Vec<_>>()));
                        break;
                    }
                    stand = st.position;
                }
                if stand.y - st.position.y > 30.0 {
                    tief.push(format!("{name} Richtung {k}: von {:?} ohne Boden", rein(d, stand)));
                    break;
                }
            }
            n += 1;
        }
    }
    c.check(tief.is_empty(), || format!("{} von {n} Läufen fallen tief, zuerst {:?}", tief.len(), &tief[..tief.len().min(25)]));
    c.note(&format!("{n} Läufe nach allen Seiten, springend: {} fallen tief", tief.len()));
    Ok(())
}

/// Gut Lindenhof's frame in the town (content/stadt/gut.jfs: ORT, HOEHE)
fn g(x: f64, y: f64, z: f64) -> Vec3 {
    let o = crate::schloss_bilder::GUT;
    Vec3::new(o[0] + x, o[1] + y, o[2] + z)
}

fn gut(c: &mut Ctx, b: &Burg) -> Result<(), String> {
    // ---- the car: from the road through the gate, once round the linden, out again
    let mut bahn: Vec<Vec3> = [(44.0, 0.0), (36.0, 0.0), (28.0, 0.5), (20.0, 3.0)].iter().map(|q| g(q.0, 0.0, q.1)).collect();
    for k in 1..12 {
        let (sn, cs) = sincos((20.0 + 27.0 * k as f64).to_radians());
        bahn.push(g(11.0 * cs, 0.0, 11.0 * sn));
    }
    bahn.extend([(18.0, -4.0), (26.0, -0.6), (36.0, 0.0), (52.0, 0.0), (70.0, 0.0)].iter().map(|q| g(q.0, 0.0, q.1)));
    let mut s = b.spiel(Ort { ort: g(58.0, 0.0, 2.2), gier: 0.0 }, Ort { ort: g(58.0, 0.05, 0.0), gier: core::f64::consts::FRAC_PI_2 })?;
    for _ in 0..60 {
        s.tick(&Eingabe::default());
    }
    s.benutzen("auto");
    c.check(s.modus == Modus::ImAuto, || String::from("Gut Lindenhof: nicht im Wagen"));
    let (i, ab, _, t) = fahre(&mut s, &bahn);
    c.check(i == bahn.len(), || format!("Gut Lindenhof: der Wagen kommt bis zum Punkt {i} von {}, steht bei {:?}", bahn.len(), s.auto_lage().pos - g(0.0, 0.0, 0.0)));
    c.note(&format!("Gut Lindenhof: hinein, um die Linde und hinaus: {t:.0} s, höchstens {ab:.1} m neben der Linie"));
    // ---- the figure: to the barn, the stable, the well, the shed, up the steps to the door, through the field gate and round into the garden
    let mut s = b.spiel(Ort { ort: g(24.0, 0.03, 0.0), gier: 0.0 }, Ort { ort: g(58.0, 0.05, 0.0), gier: 0.0 })?;
    let weg = [(12.0, 0.0, 10.0), (0.0, 0.0, 28.0), (-26.0, 0.0, 2.0), (-20.0, 0.0, -24.0), (-3.0, 0.0, -27.5), (0.0, 0.0, -28.5), (0.0, 0.89, -32.2), (0.0, 0.0, -28.5), (16.0, 0.0, -26.0), (22.5, 0.0, -22.0), (16.0, 0.0, -26.0), (0.0, 0.0, -27.5), (-24.0, 0.0, -27.4), (-34.0, 0.0, -27.4), (-34.0, 0.0, -44.0), (-24.0, 0.0, -49.0), (-5.0, 0.0, -50.0), (0.0, 0.0, -51.5), (0.0, 0.89, -47.2)];
    let w = weg.iter().map(|q| Schritt::Gehe { ziel: g(q.0, q.1, q.2), laufen: true, nah: 0.5 }).collect();
    let (e, _) = spiele(&mut s, w);
    c.check(e.is_none(), || format!("Gut Lindenhof, zu Fuß: {e:?}"));
    // ---- nowhere a hole: from every second metre of the yard down to a floor close to y = 0
    let mut loch = Vec::new();
    for i in -14..=14 {
        for k in -14..=14 {
            let q = g(2.0 * i as f64 + 0.13, 0.35, 2.0 * k as f64 + 0.07);
            if s.sim.world().ray_cast(q, Vec3::new(0.0, -1.0, 0.0), 0.6, &Filter::mask(EBENE_WELT)).is_none() {
                loch.push((2 * i, 2 * k));
            }
        }
    }
    c.check(loch.is_empty(), || format!("Gut Lindenhof: kein Boden an {} Stellen, zuerst {:?}", loch.len(), &loch[..loch.len().min(5)]));
    Ok(())
}

/// the baked world of --NAME, without it the town of --welt (skipped when that is not the whole town)
fn gebacken(c: &mut Ctx, name: &str) -> Option<crate::welt::Welt> {
    let genannt = crate::arg(&format!("--{name}"));
    let Some(ordner) = genannt.clone().or_else(crate::welt::ordner) else {
        c.note(&format!("{name}: keine gebackene Stadt (--welt): dort nichts geprüft"));
        return None;
    };
    match crate::welt::Welt::laden(&ordner) {
        Ok(w) if genannt.is_none() && !Orte::eingebaut().is_ok_and(|o| w.ganze_stadt(&o)) => {
            c.note(&format!("{name}: {ordner} ist nicht die ganze Stadt: dort nichts geprüft"));
            None
        }
        Ok(w) => Some(w),
        Err(e) => {
            c.check(false, || e);
            None
        }
    }
}

pub fn run(c: &mut Ctx) {
    let Some(d) = daten(c) else { return };
    type Probe = fn(&mut Ctx, &Burg) -> Result<(), String>;
    for (name, proben) in [("schloss", &[("orte", orte as Probe), ("weg", weg), ("wagen", wagen), ("fallen", fallen)][..]), ("gut", &[("gut", gut as Probe)][..])] {
        if crate::arg("--nur").is_some_and(|n| !proben.iter().any(|p| p.0 == n)) {
            continue;
        }
        let Some(welt) = gebacken(c, name) else { continue };
        let b = Burg { d: d.clone(), welt };
        for (n, f) in proben {
            if crate::arg("--nur").is_some_and(|x| x != *n) {
                continue;
            }
            if let Err(e) = f(c, &b) {
                c.check(false, || format!("{n}: {e}"));
            }
        }
    }
}
