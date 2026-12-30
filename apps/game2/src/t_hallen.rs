// t_hallen -- (the region) vehicles in its buildings: game2 --test landstrich --teil hallen
//
//   a tank into a hall for vehicles, a lorry into a workshop, a car into a garage: at walking pace up to its gate, which goes up, in, turned round where
//   there is room, out again.  Nothing breaks, it stands on the hall's floor, the gate shuts nobody in

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::flugplatz::Land;
use game2_core::land_boden::{auf_karte, fest};
use game2_core::munster::Gelaende;
use game2_core::spiel::{Eingabe, Spiel};
use game2_core::zerstoerung::treffer::haus_an;
use game2_core::zerstoerung::werk::hausgrund;
use game2_core::zerstoerung::HausNr;
use landstrich::aufbau::{self, Aufbau, Raumart};
use landstrich::typen::{merkmal, Hausart};
use physics::math::sqrt;
use physics::Vec3;

use crate::t_land_boden::{boden, gier, lauf, panzer, spiel, wo};
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

/// a gate: its middle at the sill (region), which way it looks, half its breadth, its height, the room behind it (how deep, how broad, how far to the nearer
/// one of the walls beside the gate)
#[derive(Clone, Copy, Debug)]
pub struct Tor {
    pub ort: Vec3,
    pub aus: Vec3,
    pub halb: f64,
    pub hoch: f64,
    pub raum: [f64; 3],
}

pub fn tore(land: Land, nr: HausNr, a: &Aufbau) -> Vec<Tor> {
    let o = &land.0.orte[nr.0 as usize];
    let null = hausgrund(land, nr)[1];
    let teile = o.bestand.teile(&o.bestand.haeuser[nr.1 as usize]);
    let mut v: Vec<Tor> = Vec::new();
    let mut n = 0;
    while n < a.tueren.len() {
        let t = a.tueren[n];
        n += 1;
        if !t.tor {
            continue;
        }
        let s = &a.tafeln[t.tafel as usize];
        let mut bis = t.i.1;
        if let Some(q) = a.tueren.get(n).filter(|q| q.tafel == t.tafel && q.i.0 == bis && q.am_ende) {
            bis = q.i.1;
            n += 1;
        }
        let (lx, ly) = (a.linien_x(s), a.linien_y(s));
        let (x0, x1, y0, y1) = (lx[t.i.0 as usize], lx[bis as usize], ly[t.j.0 as usize], ly[t.j.1 as usize]);
        let (p, q) = (s.ort(0.5 * (x0 + x1), y0, 0.0), s.aussen());
        let innen = [p[0] - 1.2 * q[0], p[2] - 1.2 * q[2]];
        let raum = a.raeume.iter().find(|r| { let (u, v) = teile[r.trakt as usize].innen(innen[0], innen[1]); r.geschoss == 0 && u > r.von.0 && u < r.bis.0 && v > r.von.1 && v < r.bis.1 && r.art != Raumart::Flur });
        v.push(Tor {
            ort: Vec3::new((o.x + p[0]) as f64, null + p[1] as f64, (o.z + p[2]) as f64),
            aus: Vec3::new(q[0] as f64, 0.0, q[2] as f64),
            halb: 0.5 * (x1 - x0) as f64,
            hoch: (y1 - y0) as f64,
            raum: raum.map_or([0.0; 3], |r| {
                let w = &teile[r.trakt as usize];
                let (u, v) = w.innen(innen[0], innen[1]);
                let (b, l) = ([r.von.0, r.bis.0, u], [r.von.1, r.bis.1, v]);
                // (a gate in a long side: the room's breadth is its depth there)
                let (tief, quer) = if (q[0] * w.hin.0 + q[2] * w.hin.1).abs() > 0.7 { (l, b) } else { (b, l) };
                [(tief[1] - tief[0]) as f64, (quer[1] - quer[0]) as f64, (quer[2] - quer[0]).min(quer[1] - quer[2]) as f64]
            }),
        });
    }
    v
}

/// the vehicle the player sits in
fn mein(s: &Spiel) -> &game2_core::panzer::Panzer {
    s.panzer().unwrap_or_else(|| panzer(s, 0))
}

/// which way its hull looks
fn kurs(s: &Spiel) -> f64 {
    let r = mein(s).lage(&s.sim).rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    physics::math::atan2(-r.x, -r.z)
}

/// the player's vehicle along a line through `m` that way, forwards or backwards, until its middle is `bis` metres along it -> did it get there
pub fn gerade(s: &mut Spiel, m: Vec3, hin: Vec3, bis: f64, vor: bool, tempo: f64) -> bool {
    let mut steht = 0;
    for _ in 0..60 * 45 {
        let l = mein(s).lage(&s.sim).pos;
        let d = l - m;
        let weit = d.x * hin.x + d.z * hin.z;
        if weit >= bis {
            return true;
        }
        // (a place on the line some metres before it; backwards its tail looks there, farther, or it swings from side to side)
        let blick = weit + if vor { 5.0 } else { 9.0 };
        let ziel = [m.x + hin.x * blick, m.z + hin.z * blick];
        let soll = gier(l, ziel) + if vor { 0.0 } else { core::f64::consts::PI };
        let ab = game::camera::wrap_angle(soll - kurs(s));
        let v = mein(s).tempo(&s.sim).abs();
        let gas = if v < tempo { 0.7 } else if v > tempo + 0.7 { -0.3 } else { 0.0 };
        let lenken = (-2.6 * ab).clamp(-1.0, 1.0);
        s.tick(&Eingabe { vor: if vor { gas } else { -gas }, seite: if vor { lenken } else { -lenken }, ..NICHTS });
        if let Some(h) = crate::arg("--haus") {
            spur(s, &h, m, hin);
        }
        steht = if v < 0.12 { steht + 1 } else { 0 };
        if steht > 60 * 6 {
            return false;
        }
    }
    false
}

/// (--haus) what changes at a building's gates while a vehicle is under way: told once, when it does
fn spur(s: &mut Spiel, haus: &str, m: Vec3, hin: Vec3) {
    static LETZTE: rt::sync::SpinLock<String> = rt::sync::SpinLock::new(String::new());
    let Some((a, b)) = haus.split_once('/') else { return };
    let (Ok(a), Ok(b)) = (a.parse::<u16>(), b.parse::<u32>()) else { return };
    let nr = (a, b);
    let (l, v) = (mein(s).lage(&s.sim).pos, mein(s).tempo(&s.sim));
    let weit = (l - m).dot(hin) + mein(s).bau.halb.z;
    let g = boden(s);
    let Some(land) = Some(g.land) else { return };
    let tore: Vec<(bool, bool, bool)> = g.betreten.blaetter(nr).iter().filter(|b| b.tor).map(|b| (b.offen, b.kaputt, b.koerper.is_some())).collect();
    let weg = g.zerstoerung.mit_werk(land, nr, |w| w.stand.iter().filter(|k| **k >= 2).count());
    let t = format!("hohl {} Tore (offen, kaputt, Koerper) {tore:?} Kacheln weg {weg}", g.betreten.ist(nr));
    let was: Vec<String> = if (1..60).contains(&weg) { g.zerstoerung.mit_werk(land, nr, |w| w.stand.iter().enumerate().filter(|k| *k.1 >= 2).take(5).map(|(n, k)| { let t = w.a.tafeln.iter().find(|t| (t.erste as usize..t.erste as usize + t.nu() * t.nv()).contains(&n)); format!("{k} {}", t.map_or(String::new(), |t| { let j = n - t.erste as usize; let p = t.ort((j % t.nu()) as f32, (j / t.nu()) as f32, 0.0); format!("{:?} T{} G{} Feld {} {} von {} {} etwa {:.1?}", t.rolle, t.trakt, t.geschoss, j % t.nu(), j / t.nu(), t.nu(), t.nv(), [p[0], p[1], p[2]]) })) }).collect()) } else { Vec::new() };
    let mut alt = LETZTE.lock();
    if *alt != t {
        crate::out(&format!("    Nase {weit:.2} m hinter der Schwelle, {v:.2} m/s: {t} {was:?}\n"));
        *alt = t;
    }
}

/// how many of a building's tiles are gone
fn kaputt(s: &mut Spiel, land: Land, nr: HausNr) -> usize {
    boden(s).zerstoerung.mit_werk(land, nr, |w| w.stand.iter().filter(|k| **k >= 2).count())
}

/// a car, a cart parked on the way to a gate: a driver takes another one
fn verstellt(s: &Spiel, t: &Tor, halb: Vec3, lang: f64) -> bool {
    let m = t.ort + t.aus * (0.5 * lang + 0.4) + Vec3::new(0.0, 1.1, 0.0);
    let iso = physics::Iso::new(m, physics::Quat::from_axis_angle(Vec3::Y, physics::math::atan2(t.aus.x, t.aus.z)));
    let mut v = Vec::new();
    s.sim.world().overlap(&physics::Shape::cuboid(Vec3::new(halb.x + 0.35, 0.6, 0.5 * lang)), &iso, &physics::Filter::mask(u32::MAX), &mut v);
    !v.is_empty()
}

/// does something stand before its nose that is no part of the building: furniture, a bale
fn steht_im_weg(s: &Spiel, nr: HausNr) -> bool {
    let i = mein(s).lage(&s.sim);
    let vorn = i.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    let quer = i.rot.rotate(Vec3::X) * (mein(s).bau.halb.x - 0.2);
    let nase = i.pos + vorn * (mein(s).bau.halb.z + 0.4) + Vec3::Y * 0.7;
    let Some(b) = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()) else { return false };
    [-1.0, 0.0, 1.0].iter().flat_map(|q| b.kloetze_bei(&s.sim, nr, nase + quer * *q, 0.5)).any(|n| !["Sohle", "Treppe", "Tafel", "fremd", "davor", "Beiwerk", "Türblatt", "Hülle", "unbekannt", "("].iter().any(|k| n.starts_with(k)))
}

/// what of a building is gone, what stands before the vehicle's nose, behind its tail
fn warum(s: &mut Spiel, land: Land, nr: HausNr) -> String {
    let i = panzer(s, 0).lage(&s.sim);
    let vor = i.pos + i.rot.rotate(Vec3::new(0.0, 0.0, 1.0)) * (panzer(s, 0).bau.halb.z + 0.3);
    let k = s.karte.as_ref().and_then(|k| k.land_boden.as_ref());
    let hinten = i.pos - i.rot.rotate(Vec3::new(0.0, 0.0, 1.0)) * (panzer(s, 0).bau.halb.z + 0.3);
    let nah = |m: Vec3| -> Vec<String> { k.map_or(Vec::new(), |b| [0.5, 1.2].iter().flat_map(|y| b.kloetze_bei(&s.sim, nr, m + Vec3::new(0.0, *y, 0.0), 0.8)).collect()) };
    let (da, zurueck) = (nah(vor), nah(hinten));
    let weg = k.map_or(Vec::new(), |b| b.zerstoerung.mit_werk(land, nr, |w| w.a.tafeln.iter().enumerate().flat_map(|(n, t)| (0..t.nu() * t.nv()).filter(|k| w.stand[t.erste as usize + k] >= 2).map(|k| format!("{n} {:?} T{} G{} {:?} {:.1?}", t.rolle, t.trakt, t.geschoss, w.a.fuell[t.erste as usize + k], { let m = w.a.mitte(t, k % t.nu(), k / t.nu()); [m[0], m[1]] })).collect::<Vec<_>>()).collect()));
    format!("vor ihm {da:?}, hinter ihm {zurueck:?}; {} Kacheln weg, {:?}", weg.len(), weg.iter().take(5).collect::<Vec<_>>())
}

/// a turn on the spot until it looks that way
fn wenden(s: &mut Spiel, soll: f64, dabei: &mut dyn FnMut(&mut Spiel)) -> bool {
    for _ in 0..60 * 40 {
        let ab = game::camera::wrap_angle(soll - kurs(s));
        if ab.abs() < 0.02 {
            lauf(s, 40, &Eingabe { bremse: true, ..NICHTS });
            return true;
        }
        s.tick(&Eingabe { seite: (-3.0 * ab).clamp(-1.0, 1.0), ..NICHTS });
        dabei(s);
    }
    false
}

/// what stands behind a gate is as high as the gate: no upper floor across it that a lorry's roof takes down
pub fn decken(c: &mut Ctx, land: Land) -> Result<(), String> {
    use alloc::collections::BTreeMap;
    use landstrich::aufbau::{Fuell, Rolle};
    let mut je: BTreeMap<String, [u32; 2]> = BTreeMap::new();
    let (mut tore, mut quer, mut bei) = (0usize, 0usize, Vec::new());
    let mut n = 0u32;
    for (k, o) in land.0.orte.iter().enumerate() {
        for (i, h) in o.bestand.haeuser.iter().enumerate() {
            let nr = (k as u16, i as u32);
            let teile = o.bestand.teile(h);
            if !teile.iter().any(|t| t.hat(merkmal::TORE)) || !game2_core::betreten::kann(land, nr) {
                continue;
            }
            n += 1;
            // (garages have one storey: a few of them are enough)
            if n % if teile.iter().all(|t| t.geschosse < 2) { 31 } else { 3 } != 0 {
                continue;
            }
            let a = aufbau::aufbau(&o.bestand, i);
            for t in a.tueren.iter().filter(|t| t.tor) {
                let s = &a.tafeln[t.tafel as usize];
                let (lx, ly) = (a.linien_x(s), a.linien_y(s));
                let (x, y) = ([lx[t.i.0 as usize], lx[t.i.1 as usize]], [ly[t.j.0 as usize], ly[t.j.1 as usize]]);
                let (unten, oben) = (s.ort(x[0], y[0], 0.0)[1], s.ort(x[0], y[1], 0.0)[1]);
                let da = a.tafeln.iter().filter(|d| d.rolle == Rolle::Decke && d.o[1] > unten + 0.8 && d.o[1] < oben - 0.10).find(|d| [0.7f32, 1.8, 3.2].iter().any(|tief| {
                    let p = d.darin(s.ort(0.5 * (x[0] + x[1]), y[0], *tief));
                    let (dx, dy) = (a.linien_x(d), a.linien_y(d));
                    let (Some(u), Some(v)) = (dx.windows(2).position(|w| p[0] >= w[0] && p[0] < w[1]), dy.windows(2).position(|w| p[1] >= w[0] && p[1] < w[1])) else { return false };
                    a.fuell[d.nr(u, v)] != Fuell::Leer
                }));
                tore += 1;
                let w = &teile[s.trakt as usize];
                let e = je.entry(format!("{:?} {} Geschosse", h.art, w.geschosse)).or_default();
                e[0] += 1;
                if let Some(d) = da {
                    quer += 1;
                    e[1] += 1;
                    if bei.len() < 8 {
                        bei.push(format!("{:?} {k}/{i}: Tor {:.1} m hoch, die Decke {:.1} m über der Schwelle", h.art, oben - unten, d.o[1] - unten));
                    }
                }
            }
        }
    }
    for (was, z) in &je {
        c.note(&format!("  {was}: {} Tore, hinter {} eine Decke quer", z[0], z[1]));
    }
    c.note(&format!("hinter {quer} von {tore} Toren liegt eine Decke quer"));
    // (a wing with gates may lie open to one of two storeys, whose floors go on into it: hardly ever)
    c.check(quer * 500 <= tore && tore > 500, || format!("hinter {quer} von {tore} Toren liegt eine Decke tiefer als das Tor hoch ist: {bei:?}"));
    Ok(())
}

/// civil vehicles the same way, forwards in, backwards out: a small car into garages, a van and a lorry into workshops, a fire engine into a hall, a tractor into a barn
pub fn zivil(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use game2_core::autos::Wagenart;
    for (a, haus) in [(Wagenart::Kleinwagen, Hausart::Garage), (Wagenart::Kompakt, Hausart::Garage), (Wagenart::Kastenwagen, Hausart::Werkstatt), (Wagenart::Koffer, Hausart::Werkstatt), (Wagenart::Feuerwehr, Hausart::Fahrzeughalle), (Wagenart::Traktor, Hausart::Scheune)] {
        let halb = mass(a);
        let (wahl, [zahl, eng]) = passende(land, haus, halb);
        let je = if c.quick { 3 } else { 6 };
        let schritt = (wahl.len() / (2 * je)).max(1);
        let (mut hinein, mut hinaus, mut heil, mut versucht, mut zu, mut dellen) = (0, 0, 0, 0, 0, 0);
        for (nr, t) in wahl.iter().step_by(schritt) {
            if versucht >= je {
                break;
            }
            let start = t.ort + t.aus * (halb.z + 11.0);
            let mut s = spiel(g, &[])?;
            // (what is parked in the yard may leave no room for a door)
            let Ok(wagen) = crate::t_land_fahren::drin(&mut s, g, a, [start.x, start.z], gier(start, [t.ort.x, t.ort.z])) else {
                zu += 1;
                continue;
            };
            if verstellt(&s, t, halb, 10.2) || (wo(&s, 0).y - fest(land, wo(&s, 0).x, wo(&s, 0).z)).abs() > 0.5 {
                zu += 1;
                continue;
            }
            versucht += 1;
            let tief = (t.raum[0] - halb.z - 0.55).min(halb.z + 1.6);
            let rein = gerade(&mut s, t.ort, t.aus * -1.0, tief, true, if t.raum[0] < 2.0 * halb.z + 4.0 { 1.0 } else { 2.4 });
            if !rein && steht_im_weg(&s, *nr) {
                // (a bale, a workbench: it stops there, as it should)
                (zu, versucht) = (zu + 1, versucht - 1);
                continue;
            }
            lauf(&mut s, 60, &Eingabe { bremse: true, ..NICHTS });
            // (over the floor under its middle: behind some gates a ramp goes up to that)
            let steht = {
                let l = mein(&s).lage(&s.sim).pos;
                s.sim.world().ray_cast(l + Vec3::Y * 1.2, -Vec3::Y, 6.0, &physics::Filter::mask(game2_core::welt::EBENE_WELT).excluding(mein(&s).koerper)).map_or(9.0, |(_, h)| h.t - 1.2)
            };
            let mut raus = rein && gerade(&mut s, t.ort, t.aus, halb.z + 7.0, false, 2.4);
            if rein && !raus {
                gerade(&mut s, t.ort, t.aus * -1.0, 1.0, true, 1.6);
                raus = gerade(&mut s, t.ort, t.aus, halb.z + 7.0, false, 1.6);
            }
            let ganz = boden(&mut s).zerstoerung.steht_ganz(*nr);
            let d = s.autos.wagen.get(&wagen).map_or(0, |w| w.delle.stoesse);
            (hinein, hinaus, heil, dellen) = (hinein + usize::from(rein), hinaus + usize::from(raus), heil + usize::from(ganz), dellen + usize::from(d > 0));
            let wo_ = if rein && raus && ganz && d == 0 { String::new() } else { format!(" bei {:.1}, {:.1}: {}", t.ort.x, t.ort.z, warum(&mut s, land, *nr)) };
            c.note(&format!("{} in {haus:?} {}/{}, Tor {:.1} x {:.1} m, Raum {:.1} x {:.1}: hinein {rein}, hinaus {raus}, das Haus ganz {ganz}, {d} Dellen; drin {steht:.2} m über dem Boden{wo_}", a.mass().name, nr.0, nr.1, 2.0 * t.halb, t.hoch, t.raum[0], t.raum[1]));
            c.check(!rein || (-0.3..0.3).contains(&steht), || format!("{} in {haus:?} {}/{}: {steht:.2} m über dem Boden der Halle", a.mass().name, nr.0, nr.1));
        }
        c.note(&format!("{} in {haus:?}: {zahl} mit Toren, {hinein} von {versucht} hinein, {hinaus} hinaus, {heil} Häuser blieben ganz, {dellen} haben Dellen ({eng} Tore zu eng, vor {zu} parkt etwas)", a.mass().name));
        c.check(versucht >= if haus == Hausart::Scheune { 1 } else { 3 } && hinein * 10 >= versucht * 8 && hinaus * 10 >= hinein * 8 && heil * 10 >= versucht * 8, || format!("{} in {haus:?}: {hinein} von {versucht} hinein, {hinaus} hinaus, {heil} Häuser heil", a.mass().name));
    }
    Ok(())
}

/// half its breadth, its height, half its length
pub fn mass(a: game2_core::autos::Wagenart) -> Vec3 {
    let h = a.mass().halb;
    Vec3::new(h[0], h[1], h[2])
}

/// a gate of each building of a kind that such a vehicle fits through, with room to drive up to it and to stand behind it; how many buildings there are with gates,
/// how many gates are too narrow
pub fn passende(land: Land, haus: Hausart, halb: Vec3) -> (Vec<(HausNr, Tor)>, [usize; 2]) {
    let mut wahl: Vec<(HausNr, Tor)> = Vec::new();
    let (mut zahl, mut eng) = (0, 0);
    for (nr, t) in mit_toren(land, haus, &mut zahl) {
        if t.halb < halb.x + 0.15 || t.hoch < halb.y + 0.1 {
            eng += 1;
        } else if t.raum[0] > 2.0 * halb.z + 0.6 && frei_davor(land, &t, halb.x) && wahl.last().is_none_or(|w| w.0 != nr) {
            wahl.push((nr, t));
        }
    }
    (wahl, [zahl, eng])
}

/// the gates of the buildings of a kind, all over the land (not of every one)
fn mit_toren(land: Land, haus: Hausart, zahl: &mut usize) -> Vec<(HausNr, Tor)> {
    let mut v = Vec::new();
    for (n, o) in land.0.orte.iter().enumerate() {
        for (i, h) in o.bestand.haeuser.iter().enumerate().filter(|h| h.1.art == haus) {
            let nr = (n as u16, i as u32);
            if auf_karte((o.x + h.x) as f64, (o.z + h.z) as f64) || !o.bestand.teile(h).iter().any(|t| t.hat(merkmal::TORE)) || !game2_core::betreten::kann(land, nr) {
                continue;
            }
            *zahl += 1;
            if *zahl <= 60 || *zahl % 23 == 1 {
                v.extend(tore(land, nr, &aufbau::aufbau(&o.bestand, i)).into_iter().map(|t| (nr, t)));
            }
        }
    }
    v
}

/// nothing stands on a way (m wide on both sides of it): no wall, no fence, no tree, no heap, no parked car
pub fn weg_leer(land: Land, von: Vec3, nach: Vec3, halb: f64) -> bool {
    let (d, lang) = { let d = Vec3::new(nach.x - von.x, 0.0, nach.z - von.z); (d.normalize_or_zero(), d.length()) };
    let drin = |x: f64, z: f64, r: f64| { let q = Vec3::new(x - von.x, 0.0, z - von.z); (-r..lang + r).contains(&q.dot(d)) && (q.x * d.z - q.z * d.x).abs() < halb + r };
    land.0.orte.iter().filter(|o| (o.x as f64 - von.x).abs() + (o.z as f64 - von.z).abs() < 4000.0).all(|o| {
        let p = |x: f32, z: f32| ((o.x + x) as f64, (o.z + z) as f64);
        let b = &o.bestand;
        !b.dinge.iter().any(|q| { let (x, z) = p(q.x, q.z); drin(x, z, 1.6) })
            && !b.baeume.iter().any(|q| { let (x, z) = p(q.x, q.z); drin(x, z, 0.4) })
            && !b.zaeune.iter().any(|q| q.punkte.windows(2).any(|w| (0..=24).any(|k| { let f = k as f32 / 24.0; let (x, z) = p(w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f); drin(x, z, 0.3) })))
    })
}

/// no other building before a gate, no bank: room to drive up to it
fn frei_davor(land: Land, t: &Tor, halb: f64) -> bool {
    (1..=9).all(|k| [-1.0f64, 0.0, 1.0].iter().all(|q| {
        let p = t.ort + t.aus * (1.0 + 2.0 * k as f64) + Vec3::new(t.aus.z, 0.0, -t.aus.x) * (q * (halb + 0.3));
        haus_an(land, p.x, p.z, 0.2).is_none() && (fest(land, p.x, p.z) - t.ort.y).abs() < 1.6
    }))
}

struct Fall {
    art: Art,
    haus: Hausart,
    /// its height with what is on its roof (m)
    hoch: f64,
}

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let l = land.0;
    for f in [Fall { art: Art::Leopard, haus: Hausart::Fahrzeughalle, hoch: 2.9 }, Fall { art: Art::FmtvM1083, haus: Hausart::Werkstatt, hoch: 3.0 }, Fall { art: Art::Jeep, haus: Hausart::Garage, hoch: 2.05 }] {
        // ---- halls whose gate is broad enough, before them room to get at it
        let probe = spiel(g, &[(f.art, 0.0, 0.0, 0.0)])?;
        let halb = panzer(&probe, 0).bau.halb;
        let kette = panzer(&probe, 0).bau.antrieb == game2_core::bauart::Antrieb::Kette;
        drop(probe);
        let mut wahl: Vec<(HausNr, Tor)> = Vec::new();
        let (mut zahl, mut eng) = (0, 0);
        for (n, o) in l.orte.iter().enumerate() {
            for (i, h) in o.bestand.haeuser.iter().enumerate().filter(|h| h.1.art == f.haus) {
                if auf_karte((o.x + h.x) as f64, (o.z + h.z) as f64) || !o.bestand.teile(h).iter().any(|t| t.hat(merkmal::TORE)) || !game2_core::betreten::kann(land, (n as u16, i as u32)) {
                    continue;
                }
                zahl += 1;
                if zahl % 7 != 1 && zahl > 60 || wahl.len() >= 40 {
                    continue;
                }
                let a = aufbau::aufbau(&o.bestand, i);
                let gut = tore(land, (n as u16, i as u32), &a).into_iter().find(|t| {
                    let frei = (1..=9).all(|k| [-1.0f64, 0.0, 1.0].iter().all(|q| {
                        let p = t.ort + t.aus * (1.0 + 2.0 * k as f64) + Vec3::new(t.aus.z, 0.0, -t.aus.x) * (q * (halb.x + 0.3));
                        haus_an(land, p.x, p.z, 0.2).is_none() && (fest(land, p.x, p.z) - t.ort.y).abs() < 1.6
                    }));
                    if t.halb < halb.x + 0.15 || t.hoch < f.hoch {
                        eng += 1;
                        return false;
                    }
                    // (one that can turn round on the spot takes a gate where it has room for that)
                    let kreis = sqrt(halb.x * halb.x + halb.z * halb.z) + 0.6;
                    frei && t.raum[0] > 2.0 * halb.z + 0.6 && (!kette || t.raum[2] > kreis && t.raum[0] > 2.0 * kreis)
                });
                if let Some(t) = gut {
                    wahl.push(((n as u16, i as u32), t));
                }
            }
        }
        let je = if c.quick { 3 } else { 8 };
        // (spread over the land; some more than needed, for those somebody parked before)
        let k = if crate::arg("--haus").is_some() { wahl.len() } else { wahl.len().min(2 * je) };
        let nur = crate::arg("--haus");
        let nehmen: Vec<(HausNr, Tor)> = (0..k).map(|i| wahl[(2 * if k == 2 * je { (i * 7) % k } else { i } + 1) * wahl.len() / (2 * k)]).filter(|(nr, _)| nur.as_ref().is_none_or(|n| format!("{}/{}", nr.0, nr.1) == *n)).collect();
        let (mut hinein, mut hinaus, mut gewendet, mut heil, mut versucht, mut zu) = (0, 0, 0, 0, 0, 0);
        for (nr, t) in &nehmen {
            if versucht >= je && nur.is_none() {
                break;
            }
            let start = t.ort + t.aus * (halb.z + 11.0);
            let mut s = spiel(g, &[(f.art, start.x, start.z, gier(start, [t.ort.x, t.ort.z]))])?;
            lauf(&mut s, 60, &NICHTS);
            // (or it began in something that threw it out of the way)
            if verstellt(&s, t, halb, 10.2) || (wo(&s, 0).y - fest(land, wo(&s, 0).x, wo(&s, 0).z)).abs() > 0.5 {
                zu += 1;
                continue;
            }
            versucht += 1;
            if nur.is_some() {
                let unten: Vec<String> = (0..14).map(|k| { let p = start - t.aus * k as f64; let q = Vec3::new(p.x, fest(land, p.x, p.z) + 6.0, p.z); s.sim.world().ray_cast(q, Vec3::new(0.0, -1.0, 0.0), 30.0, &physics::Filter::mask(game2_core::panzer::IM_WEG)).map_or(String::from("nichts"), |h| format!("{:.2}", 6.0 - h.1.t)) }).collect();
                c.note(&format!("unter dem Weg: {unten:?}"));
                c.note(&format!("Start {:.2?}, er steht bei {:.2?}, der Boden {:.2}, {:.2}", start.to_array(), wo(&s, 0).to_array(), fest(land, start.x, start.z), g.hoehe(start.x, start.z)));
            }
            // (until its tail is a hand behind the wall, or its nose a stride from the back)
            let tief = (t.raum[0] - halb.z - 0.55).min(halb.z + 1.6);
            let rein = gerade(&mut s, t.ort, t.aus * -1.0, tief, true, if t.raum[0] < 2.0 * halb.z + 4.0 { 1.0 } else { 2.4 });
            let p = wo(&s, 0);
            let steht = p.y - t.ort.y;
            lauf(&mut s, 60, &Eingabe { bremse: true, ..NICHTS });
            hinein += usize::from(rein);
            let mut weg = alloc::vec![kaputt(&mut s, land, *nr)];
            let mut text = format!("{:?} {}/{} Tor {:.1} x {:.1} m, Raum {:.1} x {:.1}: hinein {rein}", f.haus, nr.0, nr.1, 2.0 * t.halb, t.hoch, t.raum[0], t.raum[1]);
            // ---- a tracked one turns round
            let mut vorwaerts = false;
            if rein && kette {
                gerade(&mut s, t.ort, t.aus * -1.0, 0.5 * t.raum[0], true, 1.6);
                lauf(&mut s, 60, &Eingabe { bremse: true, ..NICHTS });
                weg.push(kaputt(&mut s, land, *nr));
                let q = wo(&s, 0);
                let (vorher, mut seit) = (kaputt(&mut s, land, *nr), None);
                vorwaerts = wenden(&mut s, gier(q, [q.x + t.aus.x, q.z + t.aus.z]), &mut |s| {
                    if nur.is_some() && seit.is_none() && kaputt(s, land, *nr) > vorher {
                        let (p, k) = (wo(s, 0), kurs(s));
                        seit = Some(format!("bricht bei [{:.2} {:.2}] Kurs {k:.2}: {}", (p.x - t.ort.x) * t.aus.x + (p.z - t.ort.z) * t.aus.z, (p.x - t.ort.x) * t.aus.z - (p.z - t.ort.z) * t.aus.x, warum(s, land, *nr)));
                    }
                });
                if let Some(x) = seit {
                    c.note(&x);
                }
                let r = wo(&s, 0) - q;
                text += &format!(", dabei {:.1} m versetzt", sqrt(r.x * r.x + r.z * r.z));
                gewendet += usize::from(vorwaerts);
                weg.push(kaputt(&mut s, land, *nr));
                text += &format!(", gewendet {vorwaerts}");
            }
            // (backwards past what stands beside a gate: caught there he pulls forward once and comes again)
            let mut raus = rein && gerade(&mut s, t.ort, t.aus, halb.z + 7.0, vorwaerts, 2.4);
            if rein && !raus && !vorwaerts {
                gerade(&mut s, t.ort, t.aus * -1.0, 1.0, true, 1.6);
                raus = gerade(&mut s, t.ort, t.aus, halb.z + 7.0, false, 1.6);
            }
            hinaus += usize::from(raus);
            let ganz = boden(&mut s).zerstoerung.steht_ganz(*nr);
            heil += usize::from(ganz);
            if !(rein && raus && ganz) {
                weg.push(kaputt(&mut s, land, *nr));
                text += &format!(" (weg {weg:?}; {})", warum(&mut s, land, *nr));
            }
            let q = wo(&s, 0) - t.ort;
            c.note(&format!("{text}, hinaus {raus}, das Haus ganz {ganz}; drin {steht:.2} m über der Schwelle; am Ende {:.1} m vor dem Tor, {:.1} daneben", q.x * t.aus.x + q.z * t.aus.z, q.x * t.aus.z - q.z * t.aus.x));
        }
        c.note(&format!("{:?} in {:?}: {zahl} mit Toren, {hinein} von {versucht} hinein, {hinaus} hinaus, {gewendet} gewendet, {heil} blieben ganz ({eng} Tore zu eng, vor {zu} parkt etwas)", f.art, f.haus));
        c.check(nur.is_some() || versucht >= 3 && hinein * 10 >= versucht * 8 && hinaus * 10 >= hinein * 8 && heil * 10 >= versucht * 8, || format!("{:?} in {:?}: {hinein} von {versucht} hinein, {hinaus} hinaus, {heil} Häuser heil", f.art, f.haus));
    }
    Ok(())
}
