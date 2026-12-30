// t_zerstoerung -- (the region) game2 --test landstrich --teil zerstoerung (all of it), or one part of it: --teil NAME
//
//   truemmer     the damage as data (game2_core zerstoerung), no game round it: 400 bursts on a city twice, to the last byte; nothing hangs in the air;
//                what fell lies there, a third looser; kept as bytes and back, going on alike; how much a tick does
//   durchbruch   a tank goes through a town house and comes out behind it; a car stays before it, but gets into a shed; rubble under the tank
//   durchschuss  shells through a hole, beside it into the wall, a dart through a whole house; a fuse that waits; bullets
//   gefecht      a minute of battle in the largest city's middle: eight tanks, one after the other drives through streets and houses, a shell every
//                third of a second, bombs, a burning street; what a tick costs, the same twice
//   krater       holes in a meadow, a street, a runway: wheels go down into them, what rested there comes down; walls, lamps, bridges

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::flugplatz::Land;
use game2_core::land_boden::{self, fest};
use game2_core::munster::Gelaende;
use game2_core::spiel::{Eingabe, Spiel};
use game2_core::waffen;
use game2_core::zerstoerung::treffer::haus_an;
use game2_core::zerstoerung::werk::{self, hausgrund};
use game2_core::zerstoerung::{auflage, schutt, tragwerk, HausNr, Klasse, Zerstoerung};
use landstrich::orte::OrtArt;
use landstrich::typen::{Hausart, Trakt, Zaunart};
use physics::Vec3;

use crate::t_land_boden::{boden, gier, lauf, panzer, spiel, stueck, wo};
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, teil: Option<&str>) {
    let Some(land) = g.land else { return };
    let mut teil = |n: &str, f: &mut dyn FnMut(&mut Ctx) -> Result<(), String>| {
        if stueck(teil, "zerstoerung", n) {
            let t0 = plat::time_us();
            if let Err(e) = f(c) {
                c.check(false, || format!("{n}: {e}"));
            }
            c.note(&format!("({n}: {:.1} s)", (plat::time_us() - t0) as f64 / 1e6));
        }
    };
    teil("truemmer", &mut |c| truemmer(c, land));
    teil("durchbruch", &mut |c| durchbruch(c, g, land));
    teil("durchschuss", &mut |c| durchschuss(c, g, land));
    teil("gefecht", &mut |c| gefecht(c, g, land));
    teil("krater", &mut |c| krater(c, g, land));
}

/// dice of the test's own
struct Wurf(u32);

impl Wurf {
    fn n(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f64 / 16_777_216.0
    }
}

/// bursts in and about the houses of the largest city's middle, one every few ticks
fn beschiessen(z: &mut Zerstoerung, land: Land, zahl: u32) -> (usize, u64) {
    let o = land.0.orte.iter().filter(|o| o.art == OrtArt::Grossstadt).max_by_key(|o| o.bestand.haeuser.len()).unwrap_or(&land.0.orte[0]);
    let mut w = Wurf(77);
    let mut takt = z.takt();
    let mut hoechstens = 0;
    for n in 0..zahl {
        let (x, y) = ((o.x as f64) + 420.0 * (w.n() + w.n() - 1.0), (o.z as f64) + 420.0 * (w.n() + w.n() - 1.0));
        let g = haus_an(land, x, y, 0.0).map_or_else(|| fest(land, x, y), |h| hausgrund(land, h)[1]);
        let hoch = z.dach(land, x as f32, y as f32) as f64 * w.n();
        z.treffer(land, Vec3::new(x, g + hoch + 0.2, y), -Vec3::Y, if n % 40 == 0 { 100.0 } else { 9.0 }, 0.0, n + 1);
        for _ in 0..8 {
            takt += 1;
            z.tick(land, takt);
            hoechstens = hoechstens.max(z.verlauf.kacheln);
        }
    }
    (hoechstens, takt)
}

/// so much rubble lies there (m³)
fn liegt(z: &Zerstoerung) -> f64 {
    let s = auflage::SEITE as i32;
    z.auflage.seit(0).map(|(i, k)| (0..s * s).map(|n| z.auflage.zelle(i * s + n % s, k * s + n / s).hoch as f64 * 0.01).sum::<f64>()).sum()
}

fn truemmer(c: &mut Ctx, land: Land) -> Result<(), String> {
    let zahl = if c.quick { 150 } else { 400 };
    let mut a = Zerstoerung::default();
    let mut b = Zerstoerung::default();
    let t0 = plat::time_us();
    let (hoechstens, _) = beschiessen(&mut a, land, zahl);
    let ms = (plat::time_us() - t0) as f64 / 1000.0;
    beschiessen(&mut b, land, zahl);
    let (x, y) = (a.ablegen(5), b.ablegen(5));
    c.check(x == y, || String::from("zweimal derselbe Beschuss, zweierlei Trümmer"));
    // ---- kept, fetched, on with both
    let mut h = Zerstoerung::holen(&x, 5).ok_or("die Trümmer lassen sich nicht holen")?;
    c.check(h.ablegen(5) == x, || String::from("geholt ist es nicht, was abgelegt wurde"));
    c.check(Zerstoerung::holen(&x, 6).is_none() && Zerstoerung::holen(&x[..x.len() - 9], 5).is_none(), || String::from("fremde oder halbe Trümmer werden geholt"));
    c.check(a.haeuser().zip(h.haeuser()).all(|(p, q)| p == q) && h.haeuser().count() == a.haeuser().count(), || String::from("die geholten Häuser sind andere"));
    let bytes = x.len();
    // ---- until it is quiet
    let ticks = a.abwarten(land, 60 * 60 * 30);
    h.abwarten(land, 60 * 60 * 30);
    c.check(a.ruht() && h.ruht(), || String::from("nach einer halben Stunde ist noch keine Ruhe"));
    let klassen = |z: &Zerstoerung| z.haeuser().fold([0u32; 5], |mut k, (_, s)| { k[s.klasse as usize] += 1; k });
    let (p, q) = (klassen(&a), klassen(&h));
    c.check((0..5).all(|k| p[k].abs_diff(q[k]) <= 2 + p[k] / 20), || format!("abgelegt und geholt geht es anders weiter: {p:?}, {q:?}"));
    // ---- nothing hangs in the air
    let haengt: usize = a.haeuser().filter(|(_, s)| !s.stand.is_empty()).map(|(n, s)| tragwerk::haengt(land, n, s)).sum();
    c.check(haengt == 0, || format!("{haengt} Kacheln hängen in der Luft"));
    // ---- what fell lies there
    let (fiel, da) = (a.gefallen * schutt::LOCKER as f64, liegt(&a));
    c.check((da / fiel - 1.0).abs() < 0.02, || format!("{:.0} m³ fielen, das sind lose {fiel:.0}; es liegen {da:.0}", a.gefallen));
    c.check(hoechstens < 40_000, || format!("{hoechstens} Kacheln in einem Takt"));
    c.check(p[2] + p[3] + p[4] > 20 && p[1] > 20, || format!("so sieht keine beschossene Stadt aus: {p:?}"));
    c.note(&format!("{zahl} Einschläge in {ms:.0} ms ({:.2} ms je Takt), dann {ticks} Takte bis Ruhe; Häuser heil, mit Löchern, ohne Dach, ausgebrannt, Stumpf: {p:?}; {:.0} m³ gefallen, {da:.0} m³ Schutt; {:.0} kB abgelegt; höchstens {hoechstens} Kacheln je Takt", ms / (8 * zahl) as f64, a.gefallen, bytes as f64 / 1000.0));
    Ok(())
}

/// a building of one wing that stands free, level ground before and behind it: its number, its wing
pub fn freies_haus(land: Land, art: &[Hausart], mass: [f32; 2], frei: f32, sockel: [f64; 2]) -> Option<(HausNr, Trakt, Vec3)> {
    for (n, o) in land.0.orte.iter().enumerate().filter(|o| matches!(o.1.art, OrtArt::Dorf | OrtArt::Stadt)) {
        for (m, h) in o.bestand.haeuser.iter().enumerate().filter(|h| art.contains(&h.1.art)) {
            let t = o.bestand.teile(h);
            // (one that is being built takes no damage)
            if t.len() > 2 || !werk::bricht(land, (n as u16, m as u32)) || t[0].tief < mass[0] || t[0].tief > mass[1] || t[0].breit < if art.contains(&Hausart::Schuppen) { 2.6 } else { 7.0 } {
                continue;
            }
            let t = t[0];
            let mitte = Vec3::new((o.x + t.x) as f64, 0.0, (o.z + t.z) as f64);
            let y = fest(land, mitte.x, mitte.z);
            let hoch = hausgrund(land, (n as u16, m as u32))[1] - fest(land, mitte.x + (t.hin.0 * (0.5 * t.tief + 1.0)) as f64, mitte.z + (t.hin.1 * (0.5 * t.tief + 1.0)) as f64);
            if !(sockel[0]..sockel[1]).contains(&hoch) {
                continue;
            }
            let gut = (-40..=40).all(|k| {
                let s = k as f32 / 40.0 * (0.5 * t.tief + frei);
                (-2..=2).all(|q| {
                    let q = q as f32 * 1.6;
                    let (x, z) = (o.x + t.x + t.hin.0 * s - t.hin.1 * q, o.z + t.z + t.hin.1 * s + t.hin.0 * q);
                    let da = s.abs() < 0.5 * t.tief + 1.0;
                    (da || land.0.dach(x, z) == 0.0) && !land.0.wasser.nass(x, z, 1.0) && land.0.kronen(x, z) == 0.0 && (fest(land, x as f64, z as f64) - y).abs() < 0.9
                        && o.bestand.baeume.iter().all(|b| (b.x + o.x - x).abs() > 1.5 || (b.z + o.z - z).abs() > 1.5)
                })
            });
            // (no wall of stone in the way either)
            let mauer = o.bestand.zaeune.iter().filter(|z| matches!(z.art, Zaunart::Stadtmauer | Zaunart::Kaimauer)).flat_map(|z| z.punkte.iter()).any(|p| (p.0 - t.x).abs() < 40.0 && (p.1 - t.z).abs() < 40.0);
            if gut && !mauer {
                return Some(((n as u16, m as u32), t, Vec3::new(mitte.x, y, mitte.z)));
            }
        }
    }
    None
}

/// whole buildings with something before one of their walls that is no wall, level open ground before it: which, the middle of that wall on the ground, the way out
fn mit_beiwerk(land: Land, was: &str, zahl: usize) -> Vec<(HausNr, Vec3, Vec3)> {
    use landstrich::typen::merkmal;
    let mut v = Vec::new();
    for (k, o) in land.0.orte.iter().enumerate() {
        for (i, h) in o.bestand.haeuser.iter().enumerate() {
            let t = o.bestand.teile(h);
            let nr = (k as u16, i as u32);
            let waende: Vec<(usize, usize)> = match was {
                "Gerüst" => (0..1).flat_map(|t| (0..4).map(move |n| (t, n))).filter(|(k, n)| landstrich::rohbau::geruest_am_haus(&t[*k])[*n] > 0.0).collect(),
                "Säulen" => (0..t.len()).filter(|k| t[*k].hat(merkmal::ARKADE) && landstrich::vorbau::vorbau(h.art, t, *k).is_some()).map(|k| (k, 0)).collect(),
                _ => if matches!(h.art, Hausart::Kirche) && !landstrich::kirchenbau::pfeiler(t, 0).is_empty() { alloc::vec![(0, 1), (0, 3)] } else { Vec::new() },
            };
            for (k, n) in waende {
                let w = landstrich::kirchenbau::wand(&t[k], n);
                let ort = |a: f32, b: f32| { let p = w.ort(a, b); (o.x + p.0, o.z + p.1) };
                let y = fest(land, ort(0.0, 2.0).0 as f64, ort(0.0, 2.0).1 as f64);
                // (nor one whose floor lies as high as a wall: a tank climbs no plinth of a metre)
                let frei = werk::bricht(land, nr) && hausgrund(land, nr)[1] - y < 0.6 && (2..=19).all(|b| (-2..=2).all(|a| {
                    let (x, z) = ort(a as f32 * 1.1, b as f32);
                    land.0.dach(x, z) == 0.0 && !land.0.wasser.nass(x, z, 1.0) && (fest(land, x as f64, z as f64) - y).abs() < 0.9
                        && o.bestand.baeume.iter().all(|b| (b.x + o.x - x).abs() > 1.2 || (b.z + o.z - z).abs() > 1.2) && o.bestand.dinge.iter().all(|b| (b.x + o.x - x).abs() > 1.6 || (b.z + o.z - z).abs() > 1.6)
                        && o.bestand.zaeune.iter().all(|q| q.punkte.windows(2).all(|w| (0..=16).all(|k| { let f = k as f32 / 16.0; let p = (w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f); (p.0 + o.x - x).abs() > 1.6 || (p.1 + o.z - z).abs() > 1.6 })))
                }));
                if frei {
                    let p = ort(0.0, 0.0);
                    v.push((nr, Vec3::new(p.0 as f64, y, p.1 as f64), Vec3::new(w.aus.0 as f64, 0.0, w.aus.1 as f64)));
                    if v.len() >= zahl {
                        return v;
                    }
                }
            }
        }
    }
    v
}

/// a tick of a drive: how far before the building's middle, how high, how deep under the land, how fast; how high the ground is there, what fell; what it took
struct Schritt {
    weit: f64,
    hoch: f64,
    tief: f64,
    tempo: f64,
    schutt: f64,
    gefallen: f64,
    us: u64,
    was: String,
}

/// a battle tank at full throttle at a building's front (its middle, which way it looks, half its depth)
fn durchfahrt(g: &Arc<Gelaende>, m: Vec3, vorn: Vec3, von: Vec3, halb: f64) -> Result<(Spiel, Vec<Schritt>), String> {
    let land = g.land.ok_or("kein Land")?;
    let mut s = spiel(g, &[(Art::Leopard, von.x, von.z, gier(von, [m.x, m.z]))])?;
    boden(&mut s).messen = Some(|| plat::time_us() as u64);
    let mut v = Vec::new();
    for _ in 0..60 * 22 {
        let t0 = plat::time_us();
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        let us = (plat::time_us() - t0) as u64;
        let p = wo(&s, 0);
        let tempo = s.sim.velocity(panzer(&s, 0).koerper).map_or(0.0, |v| v.0.length());
        let b = boden(&mut s);
        let weit = (p - m).dot(vorn);
        v.push(Schritt { weit, hoch: p.y - m.y, tief: p.y - fest(land, p.x, p.z), tempo, schutt: b.hoehe(p.x, p.z) - m.y, gefallen: b.zerstoerung.gefallen, us, was: format!("{:?} {:?}", b.zeiten, b.zerstoerung.verlauf) });
        if weit < -(halb + 6.0) {
            break;
        }
    }
    Ok((s, v))
}

/// (--spur) what the tank touches at the end
pub(crate) fn haelt(c: &mut Ctx, s: &Spiel, wer: usize, nr: HausNr, m: Vec3, vorn: Vec3) {
    let l = s.sim.world().body(panzer(s, wer).koerper).map(|k| (k.shape.clone(), k.iso));
    if let Some((form, iso)) = l {
        let mut v = Vec::new();
        s.sim.world().contacts(&form, &iso, 0.05, &physics::Filter { exclude: Some(panzer(s, wer).koerper), ..physics::Filter::mask(u32::MAX) }, &mut v);
        for (id, k) in v.iter().take(12) {
            let d = k.point - m;
            c.note(&format!("  berührt {:.1} m vor der Mitte, {:.1} daneben, {:.2} hoch, Normale {:.2?}: {}", d.dot(vorn), d.x * vorn.z - d.z * vorn.x, d.y, k.normal.to_array(), s.karte.as_ref().and_then(|q| q.land_boden.as_ref()).map_or(String::new(), |q| q.klotz(nr, id))));
            if let Some(b) = s.sim.world().body(*id) {
                let (q, r) = (b.iso.pos - m, b.shape.aabb(&physics::Iso::IDENTITY));
                c.note(&format!("    ein Körper {:.2?} groß, seine Mitte {:.2} m vor der Mitte, {:.2} daneben, {:.2} hoch", (r.max - r.min).to_array(), q.dot(vorn), q.x * vorn.z - q.z * vorn.x, q.y));
            }
        }
    }
}

fn durchbruch(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let (nr, t, m) = freies_haus(land, &[Hausart::Wohnhaus, Hausart::Stadthaus, Hausart::Bauernhaus], [8.0, 14.0], 32.0, [0.0, 0.5]).ok_or("kein freies Haus")?;
    let vorn = Vec3::new(t.hin.0 as f64, 0.0, t.hin.1 as f64);
    let von = m + vorn * (0.5 * t.tief as f64 + 26.0);
    c.note(&format!("Haus {nr:?}: {:.0} x {:.0} m, {} Geschosse, Boden {:.2} m über dem Weg", t.breit, t.tief, t.geschosse, hausgrund(land, nr)[1] - m.y));
    // ---- a tank
    // (three times the same: to the last bit alike, and the least a tick took is what it costs, whatever else this machine does)
    let mut laeufe = Vec::new();
    for _ in 0..3 {
        laeufe.push(durchfahrt(g, m, vorn, von, 0.5 * t.tief as f64)?);
    }
    let gleich = laeufe.windows(2).all(|w| w[0].1.len() == w[1].1.len() && w[0].1.iter().zip(&w[1].1).all(|(a, b)| a.weit.to_bits() == b.weit.to_bits() && a.hoch.to_bits() == b.hoch.to_bits()));
    c.check(gleich, || String::from("dieselbe Fahrt verläuft jedes Mal anders"));
    let kosten: Vec<u64> = (0..laeufe[0].1.len()).map(|n| laeufe.iter().filter_map(|l| l.1.get(n)).map(|x| x.us).min().unwrap_or(0)).collect();
    let (mut s, schritte) = laeufe.pop().ok_or("keine Fahrt")?;
    if crate::flag("--spur") {
        // (what stands on its way, what holds it at the end)
        let o = &land.0.orte[nr.0 as usize];
        c.note(&format!("  {:?}, Stand {:?}, {:?}", o.bestand.haeuser[nr.1 as usize].art, landstrich::rohbau::Stand::von(o.bestand.haeuser[nr.1 as usize].art, &t), t));
        let da = |x: f32, z: f32| { let d = Vec3::new((o.x + x) as f64, m.y, (o.z + z) as f64) - m; let (a, b) = (d.dot(vorn), d.x * vorn.z - d.z * vorn.x); (a.abs() < 32.0 && b.abs() < 3.5).then_some((a, b)) };
        for d in &o.bestand.dinge {
            if let Some((a, b)) = da(d.x, d.z) { c.note(&format!("  {:?} {a:.1} m vor der Mitte, {b:.1} daneben", d.art)); }
        }
        for z in &o.bestand.zaeune {
            for w in z.punkte.windows(2) {
                if let Some((a, b)) = (0..=20).find_map(|k| { let f = k as f32 / 20.0; da(w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f) }) { c.note(&format!("  {:?} {a:.1} m vor der Mitte, {b:.1} daneben", z.art)); }
            }
        }
        haelt(c, &s, 0, nr, m, vorn);
        for (n, x) in schritte.iter().enumerate().filter(|(n, _)| n % 15 == 0 || kosten[*n] > 2500) {
            c.note(&format!("  {n}: {:.2} m vor der Mitte, Höhe {:.2}, Tempo {:.2}, Schutt {:.2}, gefallen {:.1}; {} µs, {}", x.weit, x.hoch, x.tempo, x.schutt, x.gefallen, kosten[n], x.was));
        }
    }
    let drin = |x: &&Schritt| x.weit.abs() < 0.5 * t.tief as f64;
    let langsam = schritte.iter().filter(drin).map(|x| x.tempo).fold(f64::MAX, f64::min);
    let tiefst = schritte.iter().map(|x| x.tief).fold(f64::MAX, f64::min);
    let durch = schritte.last().is_some_and(|x| x.weit < -(0.5 * t.tief as f64 + 6.0)).then_some(schritte.len());
    let mut ord = kosten.clone();
    ord.sort_unstable();
    let (mitte_us, laengster) = (kosten.iter().sum::<u64>() / kosten.len().max(1) as u64, ord.last().copied().unwrap_or(0));
    let p = wo(&s, 0);
    c.check(durch.is_some(), || format!("der Panzer kommt nicht durch: {:.1} m vor der Mitte", (p - m).dot(vorn)));
    c.check(tiefst > -0.6, || format!("er sank {tiefst:.1} m ein"));
    let k = boden(&mut s).zerstoerung.haus(nr).map(|h| h.klasse);
    c.check(k.is_some_and(|k| k >= Klasse::Loecher), || format!("das Haus ist danach {k:?}"));
    c.note(&format!("der Leopard ist nach {:.1} s durch, langsamstes Tempo {langsam:.1} m/s; ein Takt des ganzen Spiels {:.2} ms im Mittel, {:.2} ms bei 99 %, längster {:.2} ms", durch.unwrap_or(0) as f64 / 60.0, mitte_us as f64 / 1000.0, ord[ord.len() * 99 / 100] as f64 / 1000.0, laengster as f64 / 1000.0));
    // ---- what hung over the hole comes down, and back through the rubble he goes
    lauf(&mut s, 400, &Eingabe { bremse: true, ..NICHTS });
    let stand = boden(&mut s).zerstoerung.haus(nr).map(|h| (h.klasse, h.hoch));
    let (steht, haufen) = (wo(&s, 0), boden(&mut s).zerstoerung.gefallen);
    c.check(haufen > 5.0, || format!("nur {haufen:.1} m³ kamen herunter"));
    let mut zurueck = false;
    for _ in 0..60 * 30 {
        s.tick(&Eingabe { vor: -1.0, ..NICHTS });
        if (wo(&s, 0) - m).dot(vorn) > 0.5 * t.tief as f64 + 5.0 {
            zurueck = true;
            break;
        }
    }
    c.check(zurueck, || format!("rückwärts durch den Schutt kommt er nicht: von {steht:?} bis {:?}", wo(&s, 0)));
    c.note(&format!("danach {stand:?}, {haufen:.0} m³ gefallen"));
    // ---- scaffolds, a church's buttresses, an arcade's columns before a wall: none of them holds him
    for was in ["Gerüst", "Strebepfeiler", "Säulen"] {
        let v = mit_beiwerk(land, was, 3);
        for (nr, m, vorn) in &v {
            let (s, weg) = durchfahrt(g, *m, *vorn, *m + *vorn * 14.0, 0.0)?;
            if crate::flag("--spur") {
                haelt(c, &s, 0, *nr, *m, *vorn);
            }
            let ende = weg.iter().map(|x| x.weit).fold(f64::MAX, f64::min);
            c.check(ende < 0.0, || format!("{was} vor {nr:?} hält den Panzer auf: {ende:.1} m vor der Wand"));
        }
        c.note(&format!("{was}: {} Wände angefahren, {:?}", v.len(), v.iter().map(|x| x.0).collect::<Vec<_>>()));
        c.check(!v.is_empty(), || format!("kein Haus mit freiem Platz vor {was}"));
    }
    // ---- a house whose floor lies high: he pushes himself a slope
    let (hr, ht, hm) = freies_haus(land, &[Hausart::Wohnhaus, Hausart::Stadthaus, Hausart::Bauernhaus, Hausart::Reihenhaus], [7.0, 16.0], 24.0, [0.75, 1.3]).ok_or("kein Haus mit hohem Boden")?;
    let hin = Vec3::new(ht.hin.0 as f64, 0.0, ht.hin.1 as f64);
    let (_, hoch) = durchfahrt(g, hm, hin, hm + hin * (0.5 * ht.tief as f64 + 20.0), 0.5 * ht.tief as f64)?;
    let ende = hoch.last().map_or(0.0, |x| x.weit);
    c.check(ende < -(0.5 * ht.tief as f64 + 6.0), || format!("am hohen Sockel bleibt er hängen: {ende:.1} m vor der Mitte"));
    c.note(&format!("Haus {hr:?}, Boden {:.2} m über dem Weg: nach {:.1} s durch, höchstens {:.2} m hoch", hausgrund(land, hr)[1] - hm.y, hoch.len() as f64 / 60.0, hoch.iter().map(|x| x.hoch).fold(f64::MIN, f64::max)));
    // ---- a car against brick
    let mut s = spiel(g, &[(Art::Jeep, von.x, von.z, gier(von, [m.x, m.z]))])?;
    let mut nah = f64::MAX;
    for _ in 0..60 * 9 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        nah = nah.min((wo(&s, 0) - m).dot(vorn));
    }
    c.check(nah > 0.5 * t.tief as f64 - 1.5, || format!("der Geländewagen fährt durch die Ziegelwand: bis {nah:.1} m vor die Mitte"));
    // ---- into a shed of boards
    if let Some((nr, t, m)) = freies_haus(land, &[Hausart::Schuppen], [2.4, 9.0], 13.0, [0.0, 0.5]) {
        let vorn = Vec3::new(t.hin.0 as f64, 0.0, t.hin.1 as f64);
        let von = m + vorn * (0.5 * t.tief as f64 + 11.0);
        let mut s = spiel(g, &[(Art::Jeep, von.x, von.z, gier(von, [m.x, m.z]))])?;
        let mut nah = f64::MAX;
        for _ in 0..60 * 9 {
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
            nah = nah.min((wo(&s, 0) - m).dot(vorn));
        }
        let b = landstrich::aufbau::bauart(&t, Hausart::Schuppen);
        c.note(&format!("ein Schuppen {nr:?} aus {b:?}: der Geländewagen kommt {:.1} m {} seine Mitte", nah.abs(), if nah < 0.0 { "hinter" } else { "vor" }));
        c.check(nah < 0.5 * t.tief as f64 || !matches!(b, landstrich::aufbau::Bauart::Holz | landstrich::aufbau::Bauart::Blech), || format!("die Bretterwand hält den Geländewagen auf ({nah:.1} m)"));
    } else {
        c.note("kein freier Schuppen im Land: leichte Fahrzeuge gegen Bretter sind nicht geprüft");
    }
    Ok(())
}

/// a shell of the test's from a place to a place; where its story ends (the last thing that happened to it)
fn schuss(s: &mut Spiel, w: waffen::Waffe, von: Vec3, nach: Vec3) -> Option<(game2_core::gefecht::Was, Vec3)> {
    let g = s.gefecht.as_mut()?;
    let vorher = g.vorfaelle.last().map_or(0, |v| v.nr);
    let d = (nach - von).normalize_or_zero();
    g.abfeuern(w, von, d * w.v0.max(200.0), false, None);
    for _ in 0..90 {
        s.tick(&Eingabe { bremse: true, ..NICHTS });
        let g = s.gefecht.as_ref()?;
        if let Some(v) = g.vorfaelle.iter().rfind(|v| v.nr > vorher) {
            return Some((v.was, v.ort));
        }
        if g.geschosse.is_empty() {
            return None;
        }
    }
    None
}

fn durchschuss(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use game2_core::gefecht::Was;
    let (nr, t, m) = freies_haus(land, &[Hausart::Wohnhaus, Hausart::Stadthaus], [8.0, 14.0], 32.0, [0.0, 0.5]).ok_or("kein freies Haus")?;
    let vorn = Vec3::new(t.hin.0 as f64, 0.0, t.hin.1 as f64);
    let quer = Vec3::new(-vorn.z, 0.0, vorn.x);
    let halb = 0.5 * t.tief as f64;
    // (the player's vehicle stands aside)
    let seite = m + vorn * (halb + 24.0) + quer * 9.0;
    let mut s = spiel(g, &[(Art::Jeep, seite.x, seite.z, gier(seite, [m.x, m.z]))])?;
    let null = hausgrund(land, nr)[1];
    let auf = |u: f64, hoch: f64, weit: f64| Vec3::new(m.x, null + hoch, m.z) + vorn * weit + quer * u;
    // (a place of the front that is wall, not window)
    let wand = {
        let z = &boden(&mut s).zerstoerung;
        z.mit_werk(land, nr, |w| {
            (-20..=20).map(|k| k as f64 * 0.2).find(|u| {
                let p = w.hinein(auf(*u, 1.6, halb));
                w.a.tafeln.iter().filter(|t| t.rolle == landstrich::aufbau::Rolle::Aussen).any(|t| {
                    let [x, y, tief] = t.darin(p);
                    tief.abs() < 0.5 && [(-0.3, 0.0), (0.3, 0.0), (0.0, 0.3), (0.0, -0.3)].iter().all(|d| w.a.kachel(t, x + d.0, y + d.1).is_some_and(|(i, j)| w.a.fuell[t.nr(i, j)] == landstrich::aufbau::Fuell::Stoff))
                })
            })
        })
    }
    .ok_or("die Front ist nur Fenster")?;
    // ---- a high explosive shell at the wall: it bursts there, the wall is open
    let erste = schuss(&mut s, waffen::SPRENG_120, auf(wand, 1.6, halb + 20.0), auf(wand, 1.6, 0.0)).ok_or("die Granate verschwindet")?;
    let weit = |p: Vec3| (p - m).dot(vorn);
    c.check(erste.0 == Was::Sprengung && (weit(erste.1) - halb).abs() < 0.8, || format!("die Sprenggranate platzt nicht an der Wand: {erste:?}, {:.2} m von der Front", weit(erste.1) - halb));
    lauf(&mut s, 3, &NICHTS);
    // ---- the next one goes in through the hole
    let zweite = schuss(&mut s, waffen::SPRENG_120, auf(wand, 1.6, halb + 20.0), auf(wand, 1.6, 0.0)).ok_or("die zweite Granate verschwindet")?;
    c.check(zweite.0 == Was::Sprengung && weit(zweite.1) < halb - 1.5, || format!("die zweite Granate fliegt nicht durch das Loch: {zweite:?}, {:.2} m von der Front", weit(zweite.1) - halb));
    // ---- a dart goes through the whole house where nothing was before
    let hoch = 1.3 + if t.geschosse > 1 { t.hoch as f64 } else { 0.0 };
    let davor = boden(&mut s).zerstoerung.lauf();
    let pfeil = schuss(&mut s, waffen::L55_120, auf(wand, hoch, halb + 20.0), auf(wand, hoch, 0.0));
    c.check(pfeil.is_none_or(|p| weit(p.1) < -halb - 1.0), || format!("der Pfeil bleibt im Haus: {pfeil:?}, {:.1} m hinter der Front", halb - weit(pfeil.map_or(Vec3::ZERO, |p| p.1))));
    lauf(&mut s, 3, &NICHTS);
    c.check(boden(&mut s).zerstoerung.lauf() > davor, || String::from("der Pfeil lässt kein Loch"));
    // ---- a howitzer's shell from above: its fuse waits, it bursts under the roof
    let dach = land.0.dach(m.x as f32, m.z as f32) as f64;
    let h = schuss(&mut s, waffen::PZH_155, Vec3::new(m.x, null + dach + 40.0, m.z) + quer * 1.5, Vec3::new(m.x, null, m.z) + quer * 1.5).ok_or("die Haubitzengranate verschwindet")?;
    c.check(h.0 == Was::Sprengung && h.1.y < null + dach - 1.5, || format!("die Haubitzengranate platzt schon auf dem Dach: {:.1} m unter dem First", null + dach - h.1.y));
    lauf(&mut s, 200, &NICHTS);
    let k = boden(&mut s).zerstoerung.haus(nr).map(|h| (h.klasse, h.brand.is_some(), h.hoch));
    c.check(k.is_some_and(|k| k.0 >= Klasse::Loecher), || format!("und das Haus ist {k:?}"));
    // ---- bullets: panes out, no wall of brick gives way
    let vor = boden(&mut s).zerstoerung.gefallen;
    for n in 0..30 {
        let g = s.gefecht.as_mut().ok_or("kein Gefecht")?;
        let von = auf(-3.0 + 0.2 * n as f64, 1.4, halb + 15.0);
        g.abfeuern(waffen::Waffe { kaliber: 5.56, durchschlag: 6.0, v0: 850.0, spreng: 0.0, ladung: 0.0, ..waffen::KWK_88 }, von, vorn * -850.0, false, None);
        s.tick(&NICHTS);
    }
    lauf(&mut s, 5, &NICHTS);
    let nach = boden(&mut s).zerstoerung.gefallen;
    c.note(&format!("Haus {nr:?}: {k:?}; {:.1} m³ gefallen, durch dreißig Gewehrkugeln {:.2} m³ mehr", vor, nach - vor));
    Ok(())
}

fn krater(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    // ---- a meadow: a tank rests where a bomb goes off beside it: the ground is gone under half of it
    let [x, z] = crate::t_land_boden::feld(g, land, 200.0, 60.0, 0.03, 2.0, 1).ok_or("keine Wiese")?;
    let mut s = spiel(g, &[(Art::Leopard, x, z, 0.0), (Art::Jeep, x + 14.0, z, 0.0)])?;
    lauf(&mut s, 300, &NICHTS);
    let (a, b) = (wo(&s, 0), wo(&s, 1));
    let boden_da = fest(land, x + 14.0, z + 3.0);
    let Spiel { sim, karte, .. } = &mut s;
    let k = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
    k.treffer(sim, Vec3::new(x + 14.0, boden_da + 0.1, z + 3.0), Vec3::Y, 100.0, 900, true);
    let tief = k.hoehe(x + 14.0, z + 3.0) - boden_da;
    c.check(tief < -1.5, || format!("die Bombe gräbt nur {tief:.2} m"));
    lauf(&mut s, 300, &NICHTS);
    let (a2, b2) = (wo(&s, 0), wo(&s, 1));
    c.check(b2.y < b.y - 0.5, || format!("der Geländewagen schwebt über dem Krater: {:.2} m tiefer", b.y - b2.y));
    c.check((a2 - a).length() < 0.6, || format!("der Panzer daneben ist versetzt: {:.2} m", (a2 - a).length()));
    // ---- a street: a burst's hole, the wheels go through it
    let st = land.0.netz.strassen.iter().filter(|s| s.klasse == landstrich::netz::Klasse::Haupt && s.punkte.len() > 60).nth(4).ok_or("keine Straße")?;
    let (p, q) = (st.punkte[30], st.punkte[33]);
    let von = Vec3::new(p.0 as f64, 0.0, p.1 as f64);
    let d = Vec3::new((q.0 - p.0) as f64, 0.0, (q.1 - p.1) as f64).normalize_or_zero();
    let mut s = spiel(g, &[(Art::Leopard, von.x, von.z, gier(von, [q.0 as f64, q.1 as f64]))])?;
    let Spiel { sim, karte, .. } = &mut s;
    let k = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
    let mut tiefe = Vec::new();
    for n in 0..4 {
        let o = von + d * (14.0 + 7.0 * n as f64);
        let y = fest(land, o.x, o.z);
        k.treffer(sim, Vec3::new(o.x, y + 0.1, o.z), Vec3::Y, 9.0, 950 + n, true);
        tiefe.push(y - k.hoehe(o.x, o.z));
    }
    c.check(tiefe.iter().all(|t| *t > 0.25), || format!("die Straße bekommt keine Löcher: {tiefe:.2?}"));
    c.check(k.zerstoerung.kraters.iter().all(|k| k.belag == game2_core::zerstoerung::Belag::Decke), || format!("der Belag stimmt nicht: {:?}", k.zerstoerung.kraters));
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for _ in 0..60 * 9 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        let p = wo(&s, 0);
        let h = p.y - fest(land, p.x, p.z);
        (lo, hi) = (lo.min(h), hi.max(h));
    }
    let weit = (wo(&s, 0) - von).length();
    c.check(weit > 45.0 && lo > -1.6 && hi < 1.2, || format!("über die Löcher: {weit:.0} m weit, {lo:.2} bis {hi:.2} m über der Straße"));
    c.note(&format!("Krater: Wiese {:.2} m (227 kg), Straße {tiefe:.2?} m (155 mm); der Panzer fährt darüber, Wanne {lo:.2} bis {hi:.2} m über der alten Straße", -tief));
    // ---- a town's wall and a garden's, a lamp, a bridge
    let k = boden(&mut s);
    let korb = k.korb.clone();
    let mauer = land.0.orte.iter().enumerate().find_map(|(n, o)| o.bestand.zaeune.iter().enumerate().find(|z| z.1.art == Zaunart::Mauer && (1.0..2.5).contains(&z.1.hoch)).map(|z| (n, z.0)));
    if let Some((n, z)) = mauer {
        let o = &land.0.orte[n];
        let (a, b) = (o.bestand.zaeune[z].punkte[0], o.bestand.zaeune[z].punkte[1]);
        let m = Vec3::new((o.x + 0.5 * (a.0 + b.0)) as f64, 0.0, (o.z + 0.5 * (a.1 + b.1)) as f64);
        let y = fest(land, m.x, m.z);
        let Spiel { sim, karte, .. } = &mut s;
        let k = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
        let vorher = k.zerstoerung.mauern().count();
        k.treffer(sim, Vec3::new(m.x, y + 0.6, m.z), Vec3::Y, 2.3, 980, false);
        c.check(k.zerstoerung.mauern().count() > vorher, || String::from("die Gartenmauer hält einer Granate stand"));
    }
    let bruecke = korb.bruecken.iter().enumerate().find(|b| b.1.luecke.is_none() && b.1.lang() > 30.0 && b.1.linie.len() >= 2).ok_or("keine Brücke")?;
    let q = bruecke.1.linie[bruecke.1.linie.len() / 2];
    let Spiel { sim, karte, .. } = &mut s;
    let k = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
    let ort = Vec3::new(q.0 .0 as f64, q.1 as f64 + 0.1, q.0 .1 as f64);
    k.treffer(sim, ort, Vec3::Y, 9.0, 990, true);
    c.check(k.gesprengt.is_empty(), || String::from("eine Granate nimmt der Brücke die Fahrbahn"));
    k.treffer(sim, ort, Vec3::Y, 100.0, 991, true);
    let luecke = k.gesprengt.get(&(bruecke.0 as u32)).copied();
    c.check(luecke.is_some_and(|l| l[1] - l[0] > 5.0), || format!("die Bombe lässt die Brücke ganz: {luecke:?}"));
    // ---- and who rests on a bridge goes down with its deck
    let mut t = spiel(g, &[(Art::Leopard, x, z, 0.0)])?;
    let auf = (ort + Vec3::new(0.0, 0.3, 0.0), 0.0);
    t.panzer_dazu(Art::Jeep, auf, auf);
    lauf(&mut t, 240, &NICHTS);
    let vorher = wo(&t, 1);
    let Spiel { sim: tsim, karte: tkarte, .. } = &mut t;
    let tk = tkarte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
    tk.treffer(tsim, ort, Vec3::Y, 100.0, 993, true);
    lauf(&mut t, 240, &NICHTS);
    let nachher = wo(&t, 1);
    c.check((vorher.y - ort.y).abs() < 1.5 && nachher.y < vorher.y - 1.0, || format!("der Geländewagen steht in der Luft über der Lücke: {:.2} m über der Fahrbahn, dann {:.2} m tiefer", vorher.y - ort.y, vorher.y - nachher.y));
    // ---- the airfields' maps stay as they are
    let auf = Vec3::new(0.0, 12.0, 700.0);
    let vorher = k.zerstoerung.lauf();
    k.treffer(sim, auf, Vec3::Y, 100.0, 992, true);
    c.check(k.zerstoerung.lauf() == vorher && land_boden::auf_karte(auf.x, auf.z), || String::from("auf der Karte des Übungsplatzes gräbt der Landstrich"));
    Ok(())
}

/// a tick of that battle: all of it, what the damage took of it (µs), the damage's counted work
type Takt = (u64, [u64; 5], usize, usize);

fn gefechtslauf(g: &Arc<Gelaende>, land: Land, lang: u32) -> Result<(Spiel, Vec<Takt>), String> {
    let o = land.0.orte.iter().filter(|o| o.art == OrtArt::Grossstadt).max_by_key(|o| o.bestand.haeuser.len()).ok_or("keine Großstadt")?;
    let (cx, cz) = (o.x as f64, o.z as f64);
    // (eight places on its streets round the middle, each looks at the next one's)
    let mut wo_: Vec<[f64; 2]> = Vec::new();
    for n in 0..400 {
        let (s, k) = physics::math::sincos(n as f64 * 2.4);
        let r = 60.0 + n as f64 * 0.9;
        let (x, z) = (cx + r * k, cz + r * s);
        let frei = (-4..=4).all(|a| (-4..=4).all(|b| land.0.dach((x + a as f64) as f32, (z + b as f64) as f32) == 0.0)) && !land.0.wasser.nass(x as f32, z as f32, 6.0);
        if frei && wo_.iter().all(|p| (p[0] - x).abs() + (p[1] - z).abs() > 40.0) {
            wo_.push([x, z]);
        }
        if wo_.len() == 8 {
            break;
        }
    }
    let wer: Vec<(Art, f64, f64, f64)> = wo_.iter().map(|p| (Art::Leopard, p[0], p[1], gier(Vec3::new(p[0], 0.0, p[1]), [cx, cz]))).collect();
    let mut s = spiel(g, &wer)?;
    boden(&mut s).messen = Some(|| plat::time_us() as u64);
    let mut w = Wurf(4711);
    let mut v = Vec::new();
    for n in 0..lang {
        if n % 20 == 0 {
            let bombe = n % 600 == 300;
            let (x, z) = (cx + 170.0 * (w.n() + w.n() - 1.0), cz + 170.0 * (w.n() + w.n() - 1.0));
            let y = fest(land, x, z);
            let von = Vec3::new(x + 60.0 * (w.n() - 0.5), y + 130.0, z + 60.0 * (w.n() - 0.5));
            let art = if bombe { waffen::LENKBOMBE } else { waffen::PZH_155 };
            if let Some(g) = s.gefecht.as_mut() {
                g.abfeuern(waffen::Waffe { flug: waffen::PZH_155.flug, ..art }, von, (Vec3::new(x, y, z) - von).normalize_or_zero() * 320.0, false, None);
            }
        }
        let t0 = plat::time_us();
        // (from tank to tank: each drives half a minute's share)
        s.tick(&Eingabe { vor: 1.0, seite: if n % 400 > 330 { 1.0 } else { 0.0 }, wechsel: i8::from(n % 450 == 449), ..NICHTS });
        let us = (plat::time_us() - t0) as u64;
        let b = boden(&mut s);
        v.push((us, b.schaden_us, b.zerstoerung.verlauf.kacheln, b.zerstoerung.verlauf.aufbauten));
    }
    // (the ground's tick is the first thing in a tick and tells what the hits and hulls of the one before took: to the tick that was)
    for n in 0..v.len() {
        let danach = v.get(n + 1).map_or([0; 5], |t| t.1);
        v[n].1[3..].copy_from_slice(&danach[3..]);
    }
    Ok((s, v))
}

fn gefecht(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let lang = if c.quick { 1200 } else { 3600 };
    let (mut a, x) = gefechtslauf(g, land, lang)?;
    let mut alle = alloc::vec![x];
    let mut gleich = true;
    for n in 0..4 {
        let (mut b, y) = gefechtslauf(g, land, lang)?;
        gleich &= n > 0 || (0..8).all(|k| (wo(&a, k) - wo(&b, k)).length() == 0.0) && boden(&mut a).zerstoerung.ablegen(1) == boden(&mut b).zerstoerung.ablegen(1);
        alle.push(y);
    }
    c.check(gleich, || String::from("dasselbe Gefecht hinterlässt zweierlei Städte"));
    // (the least each part of a tick took in five runs: what else this machine does is not in it)
    let x: Vec<Takt> = (0..alle[0].len()).map(|n| (alle.iter().map(|l| l[n].0).min().unwrap_or(0), core::array::from_fn(|k| alle.iter().map(|l| l[n].1[k]).min().unwrap_or(0)), alle[0][n].2, alle[0][n].3)).collect();
    let kurz = |f: &dyn Fn(&Takt) -> u64| -> (f64, f64, f64, f64) {
        let mut v: Vec<u64> = x.iter().map(f).collect();
        v.sort_unstable();
        let q = |p: usize| v[(v.len() - 1) * p / 1000] as f64 / 1000.0;
        (v.iter().sum::<u64>() as f64 / v.len() as f64 / 1000.0, q(990), q(999), q(1000))
    };
    let (alles, schaden) = (kurz(&|t| t.0), kurz(&|t| t.1.iter().sum()));
    for (k, name) in ["Regeln", "Körper", "Boden", "Treffer", "Rammen"].iter().enumerate() {
        let t = kurz(&|t| t.1[k]);
        c.note(&format!("  {name}: {:.3} ms im Mittel, {:.2} bei 99 %, {:.2} bei 99,9 %, höchstens {:.2}", t.0, t.1, t.2, t.3));
    }
    if crate::flag("--spur") {
        let mut v: Vec<(u64, usize)> = x.iter().enumerate().map(|(n, t)| (t.1.iter().sum(), n)).collect();
        v.sort_unstable();
        for (us, n) in v.iter().rev().take(24) {
            c.note(&format!("  Takt {n}: {us} µs, {:?}, {} Kacheln, {} Häuser zerlegt", x[*n].1, x[*n].2, x[*n].3));
        }
    }
    c.note(&format!("Gefecht, {} s: der Schaden {:.2} ms im Mittel, {:.2} bei 99 %, {:.2} bei 99,9 %, höchstens {:.2}; das ganze Spiel {:.2}, {:.2}, {:.2}, {:.2}", lang / 60, schaden.0, schaden.1, schaden.2, schaden.3, alles.0, alles.1, alles.2, alles.3));
    let (haeuser, anders) = boden(&mut a).koerper_pruefen();
    c.check(haeuser > 10 && anders == 0, || format!("die Körper von {anders} aus {haeuser} beschädigten Häusern sind nicht, was von ihnen steht"));
    let l = &mut boden(&mut a).zerstoerung;
    let mut k = [0u32; 5];
    l.haeuser().for_each(|(_, s)| k[s.klasse as usize] += 1);
    c.note(&format!("danach: {:.0} m³ gefallen, {} Krater, Häuser heil, mit Löchern, ohne Dach, ausgebrannt, Stumpf {k:?}; höchstens {} Kacheln in einem Takt; {haeuser} Häuser mit Körpern je Tafel; {} Mal ein Haus zerlegt", l.gefallen, l.kraters.len(), x.iter().map(|t| t.2).max().unwrap_or(0), x.iter().map(|t| t.3).sum::<usize>()));
    c.check(schaden.0 < 1.0 && schaden.2 < 2.5, || format!("der Schaden kostet {:.2} ms im Mittel, {:.2} ms bei 99,9 %", schaden.0, schaden.2));
    c.check(l.gefallen > 200.0, || format!("nur {:.0} m³ gefallen", l.gefallen));
    Ok(())
}
