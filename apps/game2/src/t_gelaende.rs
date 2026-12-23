// t_gelaende -- (terrain wave) game2 --test gelaende [--welt build/game2-stadt]: the town's hills and what moves on them
// (docs/GAME2.md "Das Gelände der ganzen Stadt")
//
//   eben       the places that are to be level are, the market to the last bit
//   naehte     where a fine grid ends the coarse one goes on at the same height
//   strecken   the tram's line rises at most 5.8 %, the railway's 1 %; how sharply a crest or a dip bends the way
//   bahn       a round of the tram: every wheel on its rail, no roll back, how hard it starts and stops
//   verkehr    the wheels of everything that drives, for minutes: on the roadway; what stands does not move
//   parken     a car left in a lane: every kind of vehicle goes round it on a slope as it does without the hills, also when it had to stop
//              first for somebody who came the other way; [--minuten N]: the whole traffic behind it, with the hills and without
//   leute      the people's feet over the ground of their ways, near and far; benches, doors
//   wagen      the player's car on the steepest streets: the handbrake holds it, the foot brake too, it starts uphill
//   stand      a save from before the hills: the figure and the car stand on the ground
//   welt       (with the baked town) its collision against the ground's own height at the lanes, the rails and the pavements

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bahn::{Fahrer, Fuehrung, Phase};
use game2_core::gelaende::{Gelaende, Raster};
use game2_core::spiel::{auto_auf, Eingabe, Modus, Spiel, AUTO_HALB, AUTO_HOCH, DT, RAD_ACHSE, RAD_SPUR};
use game2_core::umfeld::{Art, Hindernis};
use game2_core::netz::{Netz, Stueck};
use game2_core::verkehr::{Sorte, FAHRBAHN};
use game2_core::welt;
use physics::math::{atan2, sqrt};
use physics::{CharacterState, Filter, Iso, Simulation, Vec3};

use crate::Ctx;

/// what lies level (content/stadt/hoehenpunkte.jfs, `eben`): its name, its height, a rectangle inside its ring
const EBEN: [(&str, f64, [f64; 4]); 7] = [
    ("Markt", 0.0, [-342.0, -72.0, -186.0, 44.0]),
    ("Bahnhof", 7.0, [-760.0, -36.0, -701.0, 52.0]),
    ("Gleise am Bahnhof", 7.0, [-812.0, -62.0, -760.0, 78.0]),
    ("Alte Brücke", -5.2, [2.0, -53.0, 62.0, -39.0]),
    ("Schloßhof", 14.0, [361.0, -300.0, 418.0, -256.0]),
    ("Schloß Hohenkalm", 20.0, [374.0, -381.0, 448.0, -324.0]),
    ("Dorfplatz Erlenried", 4.0, [582.0, 726.0, 638.0, 794.0]),
];

pub fn run(c: &mut Ctx) {
    let g = match Gelaende::eingebaut() {
        Ok(g) => Arc::new(g),
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let mut messe = |name: &str, f: &mut dyn FnMut(&mut Ctx) -> Result<(), String>| {
        if crate::arg("--teil").is_some_and(|t| !t.split(',').any(|x| x == name)) {
            return;
        }
        let t0 = plat::time_us();
        if let Err(e) = f(c) {
            c.check(false, || format!("{name}: {e}"));
        }
        c.note(&format!("{name}: {} ms", (plat::time_us() - t0) / 1000));
    };
    messe("eben", &mut |c| {
        eben(c, &g);
        Ok(())
    });
    messe("naehte", &mut |c| {
        naehte(c, &g);
        Ok(())
    });
    messe("strecken", &mut |c| strecken(c, &g));
    messe("bahn", &mut |c| bahn(c, &g));
    messe("verkehr", &mut |c| verkehr(c, &g));
    messe("parken", &mut |c| parken(c, &g));
    messe("leute", &mut |c| leute(c, &g));
    messe("wagen", &mut |c| wagen(c, &g));
    messe("stand", &mut |c| stand(c, &g));
    messe("welt", &mut |c| in_der_welt(c, &g));
}

fn eben(c: &mut Ctx, g: &Gelaende) {
    for (name, soll, [x0, z0, x1, z1]) in EBEN {
        let mut weit = 0.0f64;
        let (nx, nz) = (((x1 - x0) / 0.7) as usize, ((z1 - z0) / 0.7) as usize);
        for i in 0..=nx {
            for j in 0..=nz {
                weit = weit.max((g.hoehe(x0 + (x1 - x0) * i as f64 / nx as f64, z0 + (z1 - z0) * j as f64 / nz as f64) - soll).abs());
            }
        }
        // (the market is where the game's own flat replica stands: exactly 0)
        let grenze = if soll == 0.0 { 0.0 } else { 0.0005 };
        c.check(weit <= grenze, || format!("{name} liegt bis {weit:.4} m neben {soll}"));
    }
}

fn naehte(c: &mut Ctx, g: &Gelaende) {
    let mut zeilen = Vec::new();
    for (k, r) in g.raster.iter().enumerate() {
        let [x0, z0, x1, z1] = r.bereich;
        let mut weit = (0.0f64, [0.0; 2]);
        for (a, b) in [([x0, z0], [x1, z0]), ([x0, z1], [x1, z1]), ([x0, z0], [x0, z1]), ([x1, z0], [x1, z1])] {
            let l = (b[0] - a[0]).abs() + (b[1] - a[1]).abs();
            for i in 0..=l as usize {
                let p = [a[0] + (b[0] - a[0]) * i as f64 / l, a[1] + (b[1] - a[1]) * i as f64 / l];
                // (the next coarser grid that goes on there)
                let da = |f: &&game2_core::gelaende::Raster| p[0] > f.bereich[0] && p[1] > f.bereich[1] && p[0] < f.bereich[2] && p[1] < f.bereich[3];
                let Some(f) = g.raster[k + 1..].iter().find(da) else { continue };
                let d = (r.feld.surface(p[0], p[1]).0 - f.feld.surface(p[0], p[1]).0).abs();
                if d > weit.0 {
                    weit = (d, p);
                }
            }
        }
        zeilen.push(format!("{} {:.1} mm", r.name, weit.0 * 1000.0));
        c.check(weit.0 < 0.011, || format!("der Rand von {} liegt bei ({:.0}, {:.0}) {:.3} m neben dem gröberen Raster", r.name, weit.1[0], weit.1[1], weit.0));
    }
    c.note(&format!("Ränder der Raster: {}", zeilen.join(", ")));
}

/// a way's steepest rise over `basis` metres and its sharpest bend (how much the rise changes in a metre), and where
fn steil(laenge: f64, basis: f64, hoch: &dyn Fn(f64) -> f64) -> ([f64; 2], [f64; 2]) {
    let (mut s, mut am, mut knick) = (0.5 * basis, [0.0; 2], [0.0; 2]);
    let mut vor: Option<f64> = None;
    while s <= laenge - 0.5 * basis {
        let n = (hoch(s + 0.5 * basis) - hoch(s - 0.5 * basis)) / basis;
        if n.abs() > am[0] {
            am = [n.abs(), s];
        }
        if let Some(v) = vor {
            if (n - v).abs() > knick[0] {
                knick = [(n - v).abs(), s];
            }
        }
        vor = Some(n);
        s += 1.0;
    }
    (am, knick)
}

fn strecken(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let l = game2_core::bahn::Linie::eingebaut(g)?;
    // (over 12 m, as it was approved; between its axles the flat triangles of the ground are a little steeper here and there)
    let (am, _) = steil(l.weg.laenge(), 12.0, &|s| l.hoch(s));
    let (achsen, knick) = steil(l.weg.laenge(), 2.2, &|s| l.hoch(s));
    c.note(&format!("die Straßenbahn: höchstens {:.2} % bei {:.0} m (zwischen den Achsen {:.2} % bei {:.0} m), der schärfste Knick {:.2} % je Meter bei {:.0} m; {:.1} m bis {:.1} m hoch", am[0] * 100.0, am[1], achsen[0] * 100.0, achsen[1], knick[0] * 100.0, knick[1], l.hoch(0.0), l.hoch(l.weg.laenge())));
    c.check(am[0] <= 0.058, || format!("die Straßenbahn steigt {:.2} % bei {:.0} m", am[0] * 100.0, am[1]));
    for h in &l.halte {
        c.note(&format!("  {} ({:.0} m): {:.2} %, {:.2} m", h.name, h.s, l.steigung(h.s, 3.0) * 100.0, l.hoch(h.s)));
    }
    // (approved: about one per cent)
    let (a, b) = (g.bahn[0], g.bahn[g.bahn.len() - 1]);
    let (am, knick) = steil(b[1] - a[1], 40.0, &|s| g.gleis(a[1] + s));
    c.note(&format!("die Eisenbahn: höchstens {:.2} %, der schärfste Knick {:.3} % je Meter", am[0] * 100.0, knick[0] * 100.0));
    c.check(am[0] <= 0.011, || format!("die Eisenbahn steigt {:.2} % bei z {:.0}", am[0] * 100.0, a[1] + am[1]));
    // the lanes, by streets: the steepest
    let n = game2_core::netz::Netz::eingebaut(g)?;
    let mut alle: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for sp in n.spuren.iter().filter(|s| s.weg.laenge() > 12.0) {
        let (am, _) = steil(sp.weg.laenge(), 6.0, &|s| {
            let (p, _) = sp.weg.bei(s);
            g.hoehe(p[0], p[1])
        });
        alle.push((am, sp.weg.bei(am[1]).0));
    }
    alle.sort_by(|a, b| b.0[0].total_cmp(&a.0[0]));
    c.note(&format!("die steilsten Fahrspuren: {}", alle.iter().take(6).map(|a| format!("{:.1} % bei ({:.0}, {:.0})", a.0[0] * 100.0, a.1[0], a.1[1])).collect::<Vec<_>>().join(", ")));
    Ok(())
}

/// how far the points of a body's frame on its wheels lie from the ground, `flach` over the flat plan: the largest
fn am_boden(g: &Gelaende, lage: &Iso, raeder: &[[f64; 2]], flach: f64) -> f64 {
    raeder.iter().map(|r| (g.ueber(lage.transform_point(Vec3::new(r[0], 0.0, r[1]))) - flach).abs()).fold(0.0, f64::max)
}

fn bahn(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut a = crate::t_verkehr::Allein::neu()?;
    let r = 0.5 * a.b.masse.radstand;
    // (the rails: 1.06 m from head to head)
    let raeder = [[-0.53, -r], [0.53, -r], [-0.53, r], [0.53, r]];
    let ende = a.b.linie.halte.len() - 1;
    // from the station to the castle and back
    let mut fahrten: Vec<String> = Vec::new();
    let (mut rad, mut rueck, mut ruck, mut schub, mut brems) = ([0.0f64, 0.0], 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut genau, mut nick) = ([0.0f64, 0.0], 0.0f64);
    a.b.bereitstellen(0, &mut a.sim);
    a.b.fahrer = Fahrer::Fahrplan;
    let mut los = a.takt;
    let mut am = 0usize;
    let mut a_vor = 0.0;
    let mut steht: Option<f64> = None;
    let mut hoechst = 0.0f64;
    while a.takt < 60 * 60 * 30 && fahrten.len() < 2 {
        let vor = a.b.s;
        a.tick(&[]);
        let d = (a.b.s - vor) * a.b.richtung as f64;
        rueck = rueck.min(d);
        hoechst = hoechst.max(a.b.v);
        let lage = a.b.lage(a.b.s);
        let weit = am_boden(g, &lage, &raeder, a.b.linie.flach(a.b.s));
        if weit > rad[0] {
            rad = [weit, a.b.s];
        }
        nick = nick.max(lage.transform_vector(Vec3::Z).y.abs());
        // (the motor and the brakes, over a tenth of a second)
        if a.takt.is_multiple_of(6) {
            let x = (a.b.v - a_vor) / 0.1;
            a_vor = a.b.v;
            (schub, brems) = (schub.max(x), brems.min(x));
            ruck = ruck.max((a.b.a).abs());
        }
        // (while it stands at a stop: not a hair)
        // (from the moment it stands)
        if matches!(a.b.phase, Phase::Halt(_)) && (steht.is_some() || a.b.v == 0.0) {
            let s1 = *steht.get_or_insert(a.b.s);
            c.check(a.b.s == s1, || format!("die Bahn rollt an der Haltestelle {}: {:.4} m", a.b.linie.halte[a.b.ziel].name, a.b.s - s1));
            let ab = (a.b.s - a.b.linie.halte[a.b.ziel].s).abs();
            if ab > genau[0] {
                genau = [ab, a.b.s];
            }
            if a.b.ziel == ende && am == 0 || a.b.ziel == 0 && am == ende && a.b.richtung < 0 {
                fahrten.push(format!("{} s", (a.takt - los) / 60));
                am = a.b.ziel;
                los = a.takt;
            }
        } else {
            steht = None;
        }
    }
    c.note(&format!("eine Runde der Bahn: {}; höchstens {hoechst:.2} m/s, {schub:.2} und {brems:.2} m/s²; die Räder höchstens {:.1} mm neben der Schiene (bei {:.0} m), an den Haltestellen {:.2} m daneben, Neigung bis {:.2} %", fahrten.join(" hinauf, "), rad[0] * 1000.0, rad[1], genau[0], nick * 100.0));
    c.check(fahrten.len() == 2, || format!("die Bahn kommt nicht hin und zurück: {fahrten:?}, bei {:.0} m, {:?}", a.b.s, a.b.phase));
    c.check(rueck >= 0.0, || format!("die Bahn rollt zurück: {:.5} m in einem Takt", rueck));
    c.check(rad[0] < 0.02, || format!("ein Rad liegt {:.3} m neben der Schiene, bei {:.0} m", rad[0], rad[1]));
    c.check(genau[0] < 0.6, || format!("die Bahn hält {:.2} m neben der Haltestelle, bei {:.0} m", genau[0], genau[1]));
    c.check(hoechst < 7.3 && schub < 1.2 && brems > -1.6, || format!("die Bahn fährt {hoechst:.2} m/s, beschleunigt mit {schub:.2}, bremst mit {brems:.2} m/s²"));
    // an emergency downhill on the steepest piece: how far
    let l = a.b.linie.clone();
    let (steilst, _) = steil(l.weg.laenge(), 3.0, &|s| l.hoch(s));
    let richtung = if l.steigung(steilst[1], 3.0) > 0.0 { -1i8 } else { 1 };
    let mut wege = Vec::new();
    for r in [richtung, -richtung] {
        a.b.bereitstellen(if r > 0 { 0 } else { ende }, &mut a.sim);
        let s = steilst[1] - 30.0 * r as f64;
        (a.b.s, a.b.s_vor, a.b.v, a.b.a, a.b.richtung, a.b.phase) = (s, s, 6.9, 0.0, r, Phase::Fahrt);
        (a.b.platz, a.b.stange, a.b.fahrer) = (r as f64, if r > 0 { 0.0 } else { 1.0 }, Fahrer::Fahrplan);
        a.b.ziel = if r > 0 { ende } else { 0 };
        for k in 0..l.halte.len() {
            let v = (l.halte[k].s - s) * r as f64;
            if v > 60.0 && v < (l.halte[a.b.ziel].s - s) * r as f64 {
                a.b.ziel = k;
            }
        }
        // somebody lies on the rails
        let (p, _) = l.weg.bei(s + (a.b.masse.puffer + 20.0) * r as f64);
        let h = Hindernis { art: Art::Passant, nr: 1, ort: g.welt(Vec3::new(p[0], FAHRBAHN, p[1])), gier: 0.0, halb: [0.28, 0.28], tempo: Vec3::ZERO };
        for _ in 0..60 * 20 {
            a.tick(&[h]);
        }
        let weg = (a.b.s - s) * r as f64;
        c.check(a.b.v == 0.0 && weg < 19.5, || format!("Notbremsung bei {:.1} % aus 6,9 m/s: nach {weg:.1} m, {:.2} m/s", l.steigung(a.b.s, 3.0) * r as f64 * 100.0, a.b.v));
        wege.push(format!("{:.1} % {weg:.1} m", l.steigung(a.b.s, 3.0) * r as f64 * 100.0));
    }
    c.note(&format!("Notbremsung aus 6,9 m/s: {}", wege.join(", ")));
    // the player at the controls on the steepest piece: hands off it stands, uphill it starts with all notches, without them it rolls out
    // and stands (never back); downhill it rolls faster by itself, and the brake holds it
    let hand = |stufe: u8, bremse: f64| Fuehrung { stufe, bremse, ..Fuehrung::default() };
    let mut zeilen = Vec::new();
    for r in [-richtung, richtung] {
        a.b.bereitstellen(if r > 0 { 0 } else { ende }, &mut a.sim);
        let s = steilst[1];
        (a.b.s, a.b.s_vor, a.b.v, a.b.a, a.b.richtung, a.b.phase, a.b.platz, a.b.stange, a.b.gitter) = (s, s, 0.0, 0.0, r, Phase::Fahrt, r as f64, if r > 0 { 0.0 } else { 1.0 }, [0.0; 2]);
        (a.b.fahrer, a.b.ziel) = (Fahrer::Spieler, if r > 0 { ende } else { 0 });
        let lauf = |a: &mut crate::t_verkehr::Allein, sek: u64, f: Fuehrung| {
            let (von, mut zurueck) = (a.b.s, 0.0f64);
            for _ in 0..60 * sek {
                a.b.fuehrung = f;
                let vor = a.b.s;
                a.tick(&[]);
                zurueck = zurueck.min((a.b.s - vor) * r as f64);
            }
            ((a.b.s - von) * r as f64, a.b.v, zurueck)
        };
        let steht = lauf(&mut a, 10, hand(0, 0.0));
        let hang = a.b.hang() / 9.81;
        c.check(steht.0 == 0.0, || format!("der Triebwagen rollt bei {:.1} % ohne Hand am Schalter {:.3} m", hang * 100.0, steht.0));
        let an = lauf(&mut a, 6, hand(game2_core::bahn::STUFEN, 0.0));
        c.check(an.1 > 1.2 && an.2 >= 0.0, || format!("der Triebwagen fährt bei {:.1} % nicht an: {:.2} m/s nach 6 s", hang * 100.0, an.1));
        let aus = lauf(&mut a, 6, hand(0, 0.0));
        c.check(aus.2 >= 0.0 && (aus.1 < an.1) == (hang > 0.0), || format!("ohne Strom bei {:.1} %: von {:.2} auf {:.2} m/s, zurück {:.4} m", hang * 100.0, an.1, aus.1, aus.2));
        let br = lauf(&mut a, 8, hand(0, 1.0));
        c.check(br.1 == 0.0 && br.2 >= 0.0, || format!("die Bremse hält ihn bei {:.1} % nicht: {:.2} m/s nach 8 s", hang * 100.0, br.1));
        zeilen.push(format!("{:.1} %: nach 6 s {:.2} m/s, 6 s ohne Strom {:.2} m/s, gebremst nach {:.1} m", hang * 100.0, an.1, aus.1, br.0));
    }
    c.note(&format!("von Hand gefahren: {}", zeilen.join("; ")));
    Ok(())
}

fn verkehr(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_verkehr::Strasse::neu()?;
    let (mut rad, mut rueck, mut rueckt) = ((0.0f64, String::new()), 0.0f64, 0.0f64);
    let mut hang = (0.0f64, 0.0f64);
    let (mut nick, mut roll, mut sprung) = (0.0f64, 0.0f64, 0.0f64);
    let (mut dreh, mut neigt) = (1.0f64, (0.0f64, String::new()));
    let mut war: Vec<(u32, f64, u32, Iso)> = Vec::new();
    let takte = if c.quick { 60 * 60 * 2 } else { 60 * 60 * 12 };
    for t in 0..takte {
        s.tick(&[]);
        for f in &s.v.wagen {
            let w = f.sorte.werte();
            let l = f.lage_vor();
            // the wheels of the vehicle, the horse's feet
            let mut weit = am_boden(g, &l.wagen, &[[-0.7, -w.achse], [0.7, -w.achse], [-0.7, w.achse], [0.7, w.achse]], FAHRBAHN);
            if w.pferd > 0.0 {
                weit = weit.max(am_boden(g, &l.pferd, &[[0.0, 0.62], [0.0, -0.62]], FAHRBAHN));
            }
            if weit > rad.0 {
                rad = (weit, format!("{:?} bei ({:.0}, {:.0})", f.sorte, l.wagen.pos.x, l.wagen.pos.z));
            }
            let vorn = l.wagen.transform_vector(Vec3::Z).y;
            nick = nick.max(vorn.abs());
            roll = roll.max(l.wagen.transform_vector(Vec3::X).y.abs());
            if f.v > 1.0 {
                hang = (hang.0.min(vorn), hang.1.max(vorn));
            }
            if let Some(v) = war.iter().find(|v| v.0 == f.nr) {
                rueck = rueck.min(f.weg - v.1);
                // (what is shown is the tick before's)
                if v.2 > 2 {
                    rueckt = rueckt.max((l.wagen.pos - v.3.pos).length());
                }
                // (up and down: no wheel steps over an edge the ground does not have)
                sprung = sprung.max((l.wagen.pos.y - v.3.pos.y).abs() / DT);
                // (it lies as it goes: the nose ahead, up as much as the way it has gone goes up)
                let (d, nase) = (l.wagen.pos - v.3.pos, l.wagen.transform_vector(Vec3::Z));
                if f.v > 2.0 && v.2 == 0 && d.length() > 0.5 * f.v * DT {
                    let d = d.normalize_or_zero();
                    dreh = dreh.min(d.x * nase.x + d.z * nase.z);
                    let ab = (d.y - nase.y).abs();
                    if ab > neigt.0 {
                        neigt = (ab, format!("{:?} bei ({:.0}, {:.0})", f.sorte, l.wagen.pos.x, l.wagen.pos.z));
                    }
                }
            }
        }
        let steht = |f: &game2_core::verkehr::Fahrzeug| if f.v == 0.0 { war.iter().find(|w| w.0 == f.nr).map_or(1, |w| w.2 + 1) } else { 0 };
        let neu: Vec<_> = s.v.wagen.iter().map(|f| (f.nr, f.weg, steht(f), f.lage_vor().wagen)).collect();
        war = neu;
        if t % 600 == 0 {
            // (the focus goes through the town: what is near is worked out more finely)
            let l = &s.bahn.linie;
            let (p, _) = l.weg.bei(l.weg.laenge() * ((t / 600) % 12) as f64 / 11.0);
            s.fokus = g.welt(Vec3::new(p[0], 0.0, p[1]));
        }
    }
    c.note(&format!("{} Fahrzeuge, {} s: die Räder höchstens {:.1} cm neben der Fahrbahn ({}), Neigung bis {:.1} % längs und {:.1} % quer, hinauf bis {:.1} %, hinab bis {:.1} %, auf und ab {sprung:.2} m/s; die Nase höchstens {:.1} % anders geneigt als der Weg ({}), höchstens {:.0}° daneben", s.v.wagen.len(), takte / 60, rad.0 * 100.0, rad.1, nick * 100.0, roll * 100.0, hang.1 * 100.0, -hang.0 * 100.0, neigt.0 * 100.0, neigt.1, atan2(sqrt((1.0 - dreh * dreh).max(0.0)), dreh).to_degrees()));
    c.check(dreh > 0.9 && neigt.0 < 0.035, || format!("ein Fahrzeug liegt anders, als es fährt: {dreh:.2}, {:.3} bei {}", neigt.0, neigt.1));
    c.check(rad.0 < 0.05, || format!("ein Rad liegt {:.3} m neben der Fahrbahn: {}", rad.0, rad.1));
    c.check(rueck >= -1e-9, || format!("ein Fahrzeug rollt zurück: {rueck:.5} m"));
    c.check(rueckt < 1e-9, || format!("ein stehendes Fahrzeug bewegt sich: {rueckt:.5} m"));
    Ok(())
}

/// the town without its hills
fn ohne_huegel(g: &Gelaende) -> Result<Arc<Gelaende>, String> {
    let mut e = g.clone();
    let feld = geom::height::Heightfield::new(3, 3, 2048.0, [-2048.0, -2048.0], 0).map_err(|e| String::from(e.message()))?;
    e.raster = alloc::vec![Raster { name: String::from("eben"), feld, bereich: [-2048.0, -2048.0, 2048.0, 2048.0] }];
    Ok(Arc::new(e))
}

/// the player's car left in the middle of a lane, its middle at s
fn geparkt(n: &Netz, spur: usize, s: f64) -> Hindernis {
    let (p, d) = n.spuren[spur].weg.bei(s);
    Hindernis { art: Art::Wagen, nr: 0, ort: n.gelaende.welt(Vec3::new(p[0], FAHRBAHN, p[1])), gier: atan2(-d[0], -d[1]), halb: [AUTO_HALB.x, AUTO_HALB.z], tempo: Vec3::ZERO }
}

/// one vehicle comes upon a parked car while another stands in the lane beside it for 45 s: how far its nose is from the car then,
/// how long it takes from there until it is past (None: a minute was not enough)
fn an_geparktem(s: &mut crate::t_verkehr::Strasse, sorte: Sorte, [spur, gegen]: [usize; 2], [start, park]: [f64; 2]) -> (f64, Option<u32>) {
    const HALT: u32 = 45 * 60;
    let n = s.v.netz.clone();
    let auto = geparkt(&n, spur, park);
    s.v.nur_einer(Sorte::Karren, gegen as u16, n.spuren[gegen].weg.naechster([auto.ort.x, auto.ort.z]).s);
    let dort = s.v.wagen[0].clone();
    s.v.nur_einer(sorte, spur as u16, start);
    let w = sorte.werte();
    let mut nase = f64::NAN;
    for t in 0..HALT + 60 * 60 {
        s.v.wagen.truncate(1);
        if t < HALT {
            s.v.wagen.push(dort.clone());
        }
        s.tick(&[auto]);
        let Some(f) = s.v.wagen.first() else { return (nase, Some(t - HALT)) };
        if t == HALT - 1 {
            nase = park - auto.halb[1] - f.s - w.vorn;
        }
        if f.route[f.i] != Stueck::Spur(spur as u16) || f.s - w.hinten > park + auto.halb[1] {
            return (nase, Some(t.saturating_sub(HALT)));
        }
    }
    (nase, None)
}

/// two close behind each other come upon a parked car: how long until both are past (None: two minutes were not enough), else how near
/// the one that stands is to the car
fn zu_zweit(s: &mut crate::t_verkehr::Strasse, sorten: [Sorte; 2], spur: usize, [start, park]: [f64; 2]) -> (Option<u32>, f64) {
    let auto = geparkt(&s.v.netz.clone(), spur, park);
    let laengen = sorten.map(|x| x.werte());
    s.v.nur_einer(sorten[0], spur as u16, start + laengen[0].hinten + laengen[1].vorn + 2.0);
    let erster = s.v.wagen[0].clone();
    s.v.nur_einer(sorten[1], spur as u16, start);
    s.v.wagen.insert(0, erster);
    let mut nase = f64::NAN;
    for t in 0..120 * 60 {
        s.v.wagen.truncate(2);
        s.tick(&[auto]);
        let noch = s.v.wagen.iter().filter(|f| f.route[f.i] == Stueck::Spur(spur as u16) && f.s - f.sorte.werte().hinten < park + auto.halb[1]).last();
        let Some(f) = noch else { return (Some(t), 0.0) };
        nase = park - auto.halb[1] - f.s - f.sorte.werte().vorn;
    }
    (None, nase)
}

fn parken(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let eben = ohne_huegel(g)?;
    let (mut hang, mut flach) = (crate::t_verkehr::Strasse::auf(Some(g))?, crate::t_verkehr::Strasse::auf(Some(&eben))?);
    let n = hang.v.netz.clone();
    for s in [&mut hang, &mut flach] {
        s.bahn_da = false;
        s.fokus = Vec3::new(1e5, 0.0, 1e5);
    }
    // the lanes with room for the swing before the car and behind it, beside it another lane so near that who comes there is waited for
    // (where the road is wider they pass each other beside the car); how steep they are where one brakes
    let mut spuren: Vec<(f64, [usize; 2], [f64; 2])> = Vec::new();
    for (i, sp) in n.spuren.iter().enumerate() {
        let park = sp.weg.laenge() - 20.0;
        let start = park - 37.0;
        if start < 3.0 || sp.quer + 0.5 * sp.breite - 0.35 < 3.0 {
            continue;
        }
        let (p, _) = sp.weg.bei(park);
        let Some(j) = n.spuren.iter().position(|x| x.von == sp.nach && x.nach == sp.von && x.weg.naechster(p).abstand < 0.5 * sp.breite + 1.0) else { continue };
        let h = |s: f64| {
            let (p, _) = sp.weg.bei(s);
            g.hoehe(p[0], p[1])
        };
        spuren.push(((h(park - 10.0) - h(park - 30.0)) / 20.0, [i, j], [start, park]));
    }
    spuren.sort_by(|a, b| a.0.total_cmp(&b.0));
    let da = spuren.len();
    c.check(da > 12 && spuren[0].0 < -0.03 && spuren[da - 1].0 > 0.03, || format!("nur {da} Spuren zum Parken, keine steil genug"));
    let je = if c.quick { 2 } else { 6 };
    let wahl: Vec<_> = (0..da).filter(|k| *k < je || *k + je >= da).map(|k| spuren[k]).collect();
    let (mut anders, mut lange, mut faelle, mut knapp) = ((0.0f64, String::new()), [0u32; 2], 0, f64::INFINITY);
    let mut zwei = [0u32; 2];
    for (steigung, paar, orte) in &wahl {
        for (nr, sorte) in Sorte::ALLE.into_iter().enumerate() {
            let (a, b) = (an_geparktem(&mut hang, sorte, *paar, *orte), an_geparktem(&mut flach, sorte, *paar, *orte));
            let wo = || format!("{sorte:?} in der {} bei {:.1} %", n.spuren[paar[0]].strasse, steigung * 100.0);
            faelle += 1;
            c.check(a.1.is_some(), || format!("{} kommt an einem geparkten Wagen nicht vorbei: es steht {:.1} m davor, ohne Hügel {:.1} m und nach {:?} Takten vorbei", wo(), a.0, b.0, b.1));
            c.check(a.0 > 0.0 && b.0 > 0.0, || format!("{} hält nicht hinter dem Wagen, solange ihm jemand entgegen kommt: {:.1} m, ohne Hügel {:.1} m", wo(), a.0, b.0));
            c.check(b.1.is_some(), || format!("{} kommt ohne Hügel an einem geparkten Wagen nicht vorbei: es steht {:.1} m davor", wo(), b.0));
            for (l, x) in lange.iter_mut().zip([a.1, b.1]) {
                *l = (*l).max(x.unwrap_or(0));
            }
            knapp = knapp.min(a.0);
            if (a.0 - b.0).abs() > anders.0 {
                anders = ((a.0 - b.0).abs(), wo());
            }
            // (the second one does not follow the first up to the car, where it could not swing out any more)
            let hinten = Sorte::ALLE[(nr + 1) % Sorte::ALLE.len()];
            for (s, (l, boden)) in [&mut hang, &mut flach].into_iter().zip(zwei.iter_mut().zip(["", " ohne Hügel"])) {
                let (t, nase) = zu_zweit(s, [sorte, hinten], paar[0], *orte);
                c.check(t.is_some(), || format!("{hinten:?} hinter {}{boden} kommt an einem geparkten Wagen nicht vorbei: es steht {nase:.1} m davor", wo()));
                *l = (*l).max(t.unwrap_or(0));
            }
        }
    }
    c.note(&format!("ein geparkter Wagen in {} Spuren von {:.1} bis {:.1} %, {faelle} Fälle: alle halten mindestens {knapp:.1} m davor, am Hang höchstens {:.0} cm anders als ohne Hügel ({}); ist der Gegenverkehr fort, sind sie nach höchstens {} s vorbei, ohne Hügel nach {} s; zwei hintereinander nach höchstens {} s, ohne Hügel nach {} s", wahl.len(), wahl[0].0 * 100.0, wahl[wahl.len() - 1].0 * 100.0, anders.0 * 100.0, anders.1, lange[0] / 60, lange[1] / 60, zwei[0] / 60, zwei[1] / 60));
    // the whole traffic with the tram behind the car, where the day's player leaves it (t_tag.rs), and at the end of that lane
    let q = [-617.31, 13.25];
    let spur = (0..n.spuren.len()).min_by(|&a, &b| n.spuren[a].weg.naechster(q).abstand.total_cmp(&n.spuren[b].weg.naechster(q).abstand)).ok_or("keine Spur")?;
    let (mitte, ende) = (n.spuren[spur].weg.naechster(q).s, n.spuren[spur].weg.laenge() - 0.9);
    let minuten = crate::arg("--minuten").and_then(|m| m.parse::<u32>().ok());
    let laeufe = if minuten.is_some() { alloc::vec![(mitte, true), (mitte, false), (ende, true), (ende, false)] } else { alloc::vec![(mitte, true)] };
    for (park, huegel) in laeufe {
        let mut s = crate::t_verkehr::Strasse::auf(Some(if huegel { g } else { &eben }))?;
        let auto = geparkt(&s.v.netz.clone(), spur, park);
        // (who is right behind it as it comes to stand there stays there: here nobody is)
        s.v.wagen.retain(|f| f.route[f.i] != Stueck::Spur(spur as u16));
        let (mut steht, mut wer, mut dahinter) = (0u32, String::new(), 0usize);
        for _ in 0..minuten.unwrap_or(if c.quick { 2 } else { 6 }) * 3600 {
            s.tick(&[auto]);
            for (k, f) in s.v.wagen.iter().enumerate() {
                if f.gewartet <= steht {
                    continue;
                }
                steht = f.gewartet;
                if steht % 600 == 0 {
                    wer = format!("{:?} {} bei ({:.1}, {:.1}): {}", f.sorte, f.nr, f.ort().x, f.ort().z, s.v.steht_weil(k, &[auto]));
                }
            }
            dahinter = dahinter.max(s.v.wagen.iter().filter(|f| f.gewartet > 3600 && f.route[f.i] == Stueck::Spur(spur as u16) && f.s < park).count());
        }
        c.note(&format!("der ganze Verkehr, ein Wagen in der {} bei {park:.0} von {:.0} m geparkt, {}: das längste Stehen {} s, {dahinter} länger als eine Minute dahinter; {wer}", n.spuren[spur].strasse, n.spuren[spur].weg.laenge(), if huegel { "auf den Hügeln" } else { "ohne Hügel" }, steht / 60));
        // (at the lane's end nobody gets past by the rules, with the hills or without)
        c.check(park == ende || steht < 240 * 60, || format!("hinter einem geparkten Wagen steht jemand {} s: {wer}", steht / 60));
    }
    Ok(())
}

fn leute(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_verkehr::platte()?;
    let (mut unter, mut ueber, mut stufe) = (f64::INFINITY, f64::NEG_INFINITY, 0.0f64);
    let mut wer = String::new();
    let mut wo = [Vec3::ZERO; 2];
    let mut tempo = [[0.0f64; 2]; 2];
    for (x, z) in [(-560.0, 14.2), (-62.0, -38.0), (150.0, -60.0), (-400.0, -110.0)] {
        s.figur = CharacterState::new(g.welt(Vec3::new(x, 0.02, z)));
        for t in 0..if c.quick { 600 } else { 3600 } {
            let vor: Vec<(Vec3, bool)> = s.leben.as_ref().map_or_else(Vec::new, |l| l.passanten.leute.iter().map(|m| (m.ort, m.nah)).collect());
            s.tick(&Eingabe::default());
            let Some(l) = s.leben.as_ref() else { return Err(String::from("kein Leben")) };
            for (m, (v, nah)) in l.passanten.leute.iter().zip(&vor) {
                if matches!(m.tun, game2_core::passanten::Tun::Drin { .. }) {
                    continue;
                }
                let h = g.ueber(m.ort);
                if h < unter {
                    (unter, wo[0]) = (h, m.ort);
                }
                if h > ueber {
                    (ueber, wo[1]) = (h, m.ort);
                }
                let (dx, dz) = (m.ort.x - v.x, m.ort.z - v.z);
                let d = sqrt(dx * dx + dz * dz);
                if t > 2 && d < 0.2 {
                    // (over a kerb the feet take their time; far away nobody sees them, nor in the tick in which one comes near)
                    let auf = (g.ueber(m.ort) - g.ueber(*v)).abs();
                    if m.nah && *nah && auf > stufe {
                        stufe = auf;
                        wer = format!("{:?} {:?} bei {:?}, vorher {:?}", m.wer.art, m.tun, m.ort, v);
                    }
                    if matches!(m.tun, game2_core::passanten::Tun::Geht) {
                        let k = usize::from(!m.nah);
                        tempo[k][0] += d / DT / m.wer.tempo;
                        tempo[k][1] += 1.0;
                    }
                }
            }
        }
    }
    c.note(&format!("die Füße der Leute zwischen {unter:.3} und {ueber:.3} m über dem flachen Plan, höchstens {:.1} cm Stufe in einem Takt; ihr Tempo nah {:.3}, fern {:.3} ihres eigenen", stufe * 100.0, tempo[0][0] / tempo[0][1].max(1.0), tempo[1][0] / tempo[1][1].max(1.0)));
    c.check(unter > -0.20, || format!("jemand geht {unter:.2} m unter dem flachen Plan, bei {:?}", wo[0]));
    c.check(ueber < 0.70, || format!("jemand geht {ueber:.2} m über dem flachen Plan, bei {:?}", wo[1]));
    c.check(stufe < 0.03, || format!("jemandes Füße springen um {stufe:.3} m: {wer}"));
    // ---- the benches and the doors: over the place itself
    let Some(l) = s.leben.as_ref() else { return Err(String::from("kein Leben")) };
    let n = &l.passanten.netz;
    let (mut tief, mut hoch) = ((f64::INFINITY, 0usize), (f64::NEG_INFINITY, 0usize));
    for (i, z) in n.ziele.iter().enumerate().filter(|(_, z)| z.art.tuer()) {
        let h = z.tuer.y - z.ort.y;
        if h < tief.0 {
            tief = (h, i);
        }
        if h > hoch.0 {
            hoch = (h, i);
        }
    }
    let name = |i: usize| format!("({:.0}, {:.0}) {}", n.ziele[i].ort.x, n.ziele[i].ort.z, n.name(&n.ziele[i]));
    c.note(&format!("die Schwellen der Türen über dem Platz davor: {:.2} m {} bis {:.2} m {}", tief.0, name(tief.1), hoch.0, name(hoch.1)));
    Ok(())
}

/// a steep place of a lane: where, which way is uphill (yaw), how steep; the lane and the length on it, whether it goes uphill there
#[derive(Clone, Copy, Debug)]
pub(crate) struct Steil {
    pub ort: [f64; 2],
    pub gier: f64,
    pub hang: f64,
    pub spur: usize,
    pub s: f64,
    pub auf: bool,
}

/// the town's steepest places on its lanes, 90 m and more from each other
pub(crate) fn steile(netz: &game2_core::netz::Netz, n: usize) -> Vec<Steil> {
    let g = &netz.gelaende;
    let mut v: Vec<Steil> = Vec::new();
    for (spur, sp) in netz.spuren.iter().enumerate().filter(|(_, s)| s.weg.laenge() > 60.0 && !s.land) {
        let mut s = 20.0;
        while s < sp.weg.laenge() - 30.0 {
            let ((a, d), (b, _)) = (sp.weg.bei(s - 6.0), sp.weg.bei(s + 6.0));
            let k = (g.hoehe(b[0], b[1]) - g.hoehe(a[0], a[1])) / 12.0;
            // (looking uphill)
            let (dx, dz) = if k > 0.0 { (d[0], d[1]) } else { (-d[0], -d[1]) };
            v.push(Steil { ort: sp.weg.bei(s).0, gier: physics::math::atan2(-dx, -dz), hang: k.abs(), spur, s, auf: k > 0.0 });
            s += 6.0;
        }
    }
    v.sort_by(|a, b| b.hang.total_cmp(&a.hang));
    let mut aus: Vec<Steil> = Vec::new();
    for x in v {
        if aus.iter().all(|a| (a.ort[0] - x.ort[0]).abs() + (a.ort[1] - x.ort[1]).abs() > 90.0) {
            aus.push(x);
        }
        if aus.len() == n {
            break;
        }
    }
    aus
}

fn wagen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    let inhalt = Arc::new(game2_core::inhalt::Inhalt::eingebaut()?);
    let mut zeilen = Vec::new();
    let netz = game2_core::netz::Netz::eingebaut(g)?;
    for Steil { ort: [x, z], gier, hang: k, .. } in steile(&netz, if c.quick { 1 } else { 3 }) {
        for (blick, was) in [(gier, "hinauf"), (gier + core::f64::consts::PI, "hinab"), (gier + core::f64::consts::FRAC_PI_2, "quer")] {
            let mut s = Spiel::neu(orte.clone(), inhalt.clone(), &[]);
            welt::gelaende_boden(&mut s.sim, g, FAHRBAHN);
            s.figur = CharacterState::new(g.welt(Vec3::new(x, 0.3, z + 40.0)));
            let hin = |s: &mut Spiel| {
                s.sim.set_iso(s.wagen.koerper, auto_auf(g, x, z, blick, FAHRBAHN));
                s.sim.set_velocity(s.wagen.koerper, Vec3::ZERO, Vec3::ZERO);
            };
            // parked: nobody in it
            hin(&mut s);
            for _ in 0..120 {
                s.tick(&Eingabe::default());
            }
            let p = s.auto_lage();
            for _ in 0..60 * 20 {
                s.tick(&Eingabe::default());
            }
            let q = s.auto_lage();
            let rutscht = (q.pos - p.pos).length();
            c.check(rutscht < 0.03, || format!("der geparkte Wagen rollt bei {:.1} % ({was}): {rutscht:.2} m in 20 s", k * 100.0));
            // the wheels on the ground
            let raeder = [[-RAD_SPUR, -RAD_ACHSE], [RAD_SPUR, -RAD_ACHSE], [-RAD_SPUR, RAD_ACHSE], [RAD_SPUR, RAD_ACHSE]];
            let unten = Iso::new(q.transform_point(Vec3::new(0.0, -AUTO_HOCH, 0.0)), q.rot);
            let ab = am_boden(g, &unten, &raeder, FAHRBAHN);
            c.check(ab < 0.08, || format!("der geparkte Wagen steht bei {:.1} % ({was}) {ab:.3} m neben der Fahrbahn", k * 100.0));
            // the driver in it, nothing pressed; then full throttle
            hin(&mut s);
            s.modus = Modus::ImAuto;
            for _ in 0..60 {
                s.tick(&Eingabe { bremse: true, ..Eingabe::default() });
            }
            let p = s.auto_lage();
            for _ in 0..60 * 10 {
                s.tick(&Eingabe { bremse: true, ..Eingabe::default() });
            }
            let gebremst = (s.auto_lage().pos - p.pos).length();
            c.check(gebremst < 0.05, || format!("der Wagen rollt mit der Handbremse bei {:.1} % ({was}): {gebremst:.2} m in 10 s", k * 100.0));
            let p = s.auto_lage();
            for _ in 0..60 * 10 {
                s.tick(&Eingabe::default());
            }
            let los = (s.auto_lage().pos - p.pos).length();
            hin(&mut s);
            s.tick(&Eingabe::default());
            let p = s.auto_lage();
            let mut zurueck = 0.0f64;
            for _ in 0..60 * 6 {
                s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
                let d = s.auto_lage().pos - p.pos;
                zurueck = zurueck.min(d.dot(p.transform_vector(Vec3::new(0.0, 0.0, -1.0))));
            }
            let v = s.auto_tempo();
            if was == "hinauf" {
                c.check(v > 4.0 && zurueck > -0.25, || format!("der Wagen fährt bei {:.1} % nicht an: {v:.1} m/s nach 6 s, {zurueck:.2} m zurück", k * 100.0));
            }
            c.check(los < 0.05, || format!("der stehende Wagen rollt bei {:.1} % ({was}) von selbst los: {los:.2} m in 10 s", k * 100.0));
            zeilen.push(format!("{:.1} % {was}: geparkt {:.0} mm, Handbremse {:.0} mm, ohne alles {los:.2} m in 10 s, Vollgas nach 6 s {v:.1} m/s", k * 100.0, rutscht * 1000.0, gebremst * 1000.0));
        }
    }
    for z in zeilen {
        c.note(&z);
    }
    Ok(())
}

fn stand(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut a = crate::t_spiel::nachbau_spiel()?;
    let mut b = crate::t_spiel::nachbau_spiel()?;
    // (a save of version 2 has the flat town's places: before the station, the car on the bridge's street)
    a.figur = CharacterState::new(Vec3::new(-706.0, 0.0, 4.6));
    a.kamera_hoehe = 0.0;
    a.sim.set_iso(a.wagen.koerper, Iso::new(Vec3::new(150.0, FAHRBAHN + AUTO_HOCH, -60.0), a.auto_lage().rot));
    let bytes = game2_core::speicher::speichern(&a);
    let mut f = game::save::SaveFile::parse(&bytes, game2_core::speicher::APP).map_err(|e| format!("{e}"))?;
    f.section_mut(*b"SPIE").ok_or("kein Abschnitt SPIE")?.version = 2;
    game2_core::speicher::laden(&mut b, &f.to_bytes())?;
    let (h, w) = (g.ueber(b.figur.position), b.auto_lage());
    c.check(h.abs() < 1e-9 && b.figur.position.y > 6.9, || format!("die Figur aus einem alten Stand steht {h:.3} m über dem Boden, auf {:.2}", b.figur.position.y));
    c.check((g.ueber(w.transform_point(Vec3::new(0.0, -AUTO_HOCH, 0.0))) - FAHRBAHN).abs() < 0.01, || format!("der Wagen aus einem alten Stand steht auf {:?}", w.pos));
    c.check((b.kamera_hoehe - b.figur.position.y).abs() < 1e-9, || format!("die Kamera aus einem alten Stand folgt der Höhe {:.2}", b.kamera_hoehe));
    // the save of now changes nothing
    game2_core::speicher::laden(&mut b, &bytes)?;
    c.check(b.figur.position == a.figur.position, || String::from("ein Stand von heute verschiebt die Figur"));
    Ok(())
}

fn in_der_welt(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let Some(dir) = crate::welt::ordner() else {
        c.note("welt: ohne die gebackene Stadt (--welt build/game2-stadt) ausgelassen");
        return Ok(());
    };
    let w = crate::welt::Welt::laden(&dir)?;
    let orte = game2_core::orte::Orte::eingebaut()?;
    if !w.ganze_stadt(&orte) {
        c.note("welt: nur ein Stück der Stadt, ausgelassen");
        return Ok(());
    }
    let mut sim = Simulation::new();
    let mut zk = welt::Zellkoerper::neu();
    for z in &w.koll.cells {
        let p = format!("{}/{}", w.ordner("koll"), game::cellfile::cell_path(z.id));
        let b = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?;
        let q = <game::cells::Cell as game::Asset>::decode(&b, &mut |_| None).map_err(|e| format!("{p}: {e}"))?;
        zk.zeigen(z.id, &q.bodies, &mut sim);
    }
    let cs = w.koll.cell_size;
    let gebacken = |x: f64, z: f64| w.koll.cells.iter().any(|q| q.id.x == anim::floor(x / cs) as i32 && q.id.z == anim::floor(z / cs) as i32);
    let f = Filter::mask(welt::EBENE_WELT);
    // (from the height of a man's hip: what hangs over the street, balconies and wires, is above it)
    let grund = |x: f64, z: f64| sim.world().ray_cast(Vec3::new(x, g.hoehe(x, z) + 1.0, z), Vec3::new(0.0, -1.0, 0.0), 6.0, &f).map(|(_, h)| h.point.y - g.hoehe(x, z));
    let netz = game2_core::netz::Netz::eingebaut(g)?;
    let linie = game2_core::bahn::Linie::eingebaut(g)?;
    let leute = game2_core::wege::Netz::eingebaut(g)?;
    let mut messen = |name: &str, stellen: &[([f64; 2], f64)], grenze: f64, anteil: f64| {
        let (mut n, mut schlecht, mut loch) = (0usize, 0usize, 0usize);
        let mut ab: Vec<(f64, [f64; 2], f64)> = Vec::new();
        for (p, soll) in stellen.iter().filter(|s| gebacken(s.0[0], s.0[1])) {
            n += 1;
            match grund(p[0], p[1]) {
                Some(h) => {
                    schlecht += usize::from((h - soll).abs() > grenze);
                    ab.push(((h - soll).abs(), *p, h));
                }
                None => {
                    loch += 1;
                    ab.push((f64::INFINITY, *p, f64::NAN));
                }
            }
        }
        ab.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mitte = ab.get(ab.len() / 2).map_or(0.0, |a| a.0);
        // (the worst, one of each corner of the town)
        let mut orte: Vec<(f64, [f64; 2], f64)> = Vec::new();
        for a in ab.iter().take(schlecht + loch) {
            if orte.len() < 12 && orte.iter().all(|o| (o.1[0] - a.1[0]).abs() + (o.1[1] - a.1[1]).abs() > 25.0) {
                orte.push(*a);
            }
        }
        c.note(&format!("{name}: {n} Stellen, Mitte {:.1} mm, {schlecht} weiter als {:.0} mm daneben, {loch} ohne Boden; am schlechtesten {}", mitte * 1000.0, grenze * 1000.0, orte.iter().map(|a| format!("{:.3} bei ({:.1}, {:.1})", a.2, a.1[0], a.1[1])).collect::<Vec<_>>().join(", ")));
        c.check(n > 300 && (schlecht + loch) as f64 <= anteil * n as f64, || format!("{name}: {schlecht} von {n} Stellen liegen nicht auf dem Gelände, {loch} haben keinen Boden"));
    };
    let mut v = Vec::new();
    for sp in netz.spuren.iter().filter(|s| !s.land) {
        let mut s = 1.0;
        while s < sp.weg.laenge() {
            let (p, d) = sp.weg.bei(s);
            for q in [-1.0, 0.0, 1.0] {
                v.push(([p[0] - d[1] * q, p[1] + d[0] * q], FAHRBAHN));
            }
            s += 2.5;
        }
    }
    messen("Fahrbahnen", &v, 0.02, 0.01);
    v.clear();
    let mut s = 0.5;
    while s < linie.weg.laenge() {
        let (p, d) = linie.weg.bei(s);
        for q in [-0.53, 0.53] {
            v.push(([p[0] - d[1] * q, p[1] + d[0] * q], linie.flach(s)));
        }
        s += 1.0;
    }
    messen("Schienen", &v, 0.02, 0.01);
    v.clear();
    for i in 0..leute.kanten.len() {
        let k = &leute.kanten[i];
        let mut q = 0.4;
        while q < k.laenge {
            // (not on a kerb: beside it the ground is another)
            if !(k.von..k.bis).any(|j| leute.punkte[j as usize].marken & game2_core::wege::STUFE != 0 && (leute.strecke[j as usize] - q).abs() < 0.4) {
                let l = leute.lage(i as u16, q);
                v.push(([l.ort.x, l.ort.z], l.hoch));
            }
            q += 2.0;
        }
    }
    messen("Gehwege", &v, 0.03, 0.01);
    Ok(())
}
