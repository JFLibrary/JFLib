// t_c5 -- (Munster) game2 --test c5: the largest transport, without a window, driven by the game's own input
//
//   rollen     how it stands, how tight it turns, backwards by its engines
//   starten    light and with 120 t: the run, how near the tail comes to the runway; the landing, its reversers
//   kniet      nose door and tail doors, then the ramps, kneeling; shut again in the other order
//   durch      in at the tail and out at the nose; three vehicles behind one another, two side by side; too heavy, too high
//   abgerissen it burns out: its tail comes to rest on the ground, not in it
//   platz      from the heavy apron to the runway, round at its end, up; what stands near its wings

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart, Nutzen};
use game2_core::flugplatz::{self, BAHN_X, BAHN_Z, PLATZ_Y, SCHWER_QUER, SCHWER_STAND};
use game2_core::fracht::{Grund, C5};
use game2_core::munster::Gelaende;
use game2_core::spiel::{Eingabe, Spiel, DT};
use physics::math::{atan2, sqrt};
use physics::{Iso, Vec3};

use crate::t_jet::{am_platz, anlauf, ebene, haltung, j, rollen_nach, v, zeigen, NICHTS, XJ};
use crate::t_panzer::{lage, lauf, neigung, p, GRAD};
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    let mut e = Vec::new();
    e.push(Bauart::lesen(Art::C5).map(|b| crate::t_jet::zahlen(c, &b)));
    e.push(rollen(c));
    e.push(starten(c));
    e.push(kniet(c));
    e.push(durch(c));
    e.push(abgerissen(c));
    e.push(platz(c, &g));
    e.push(daneben(c));
    for r in e {
        if let Err(e) = r {
            c.check(false, || e);
        }
    }
}

/// the lowest place of its tail over the ground: under the sill of the ramp, where the ramp ends, under the doors' end
fn heck(l: &Iso) -> f64 {
    [Vec3::new(0.0, 2.1, -16.0), Vec3::new(0.0, 3.2, -21.0), Vec3::new(0.0, 5.5, -31.5)].iter().map(|q| l.transform_point(*q).y).fold(f64::INFINITY, f64::min)
}

/// It burns out and bursts: the tail that breaks off comes to rest on the ground, as its wreck's model has it lying, not in it.
fn abgerissen(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene(Art::C5)?;
    if let Some(g) = s.gefecht.as_mut() {
        g.beenden(&mut s.sim, 0, game2_core::panzer::Ende::Ausgebrannt, true);
    }
    lauf(&mut s, 60 * 20, &NICHTS);
    let ab = p(&s).stand(&s.sim).turm_ab.ok_or_else(|| format!("C-5: ihr Heck reißt nicht ab: {:?}", p(&s).schaden.ende))?;
    // (what is lowest at the tailplane's tip, in the middle and at the root, and the other tip, measured in the wreck's model)
    let [spitze, mitte, wurzel, oben] = [Vec3::new(-9.74, 0.0, -59.40), Vec3::new(-1.69, 0.26, -45.09), Vec3::new(-3.35, 0.14, -42.21), Vec3::new(3.18, 14.85, -52.53)].map(|q| ab.transform_point(q));
    let tief = spitze.y.min(mitte.y).min(wurzel.y);
    c.check(tief > -0.25 && spitze.y.max(wurzel.y) < 0.6 && oben.y > 13.5, || format!("C-5: das abgerissene Heck liegt mit {:.2}, {:.2} und {:.2} m über dem Boden, oben {:.1} m", spitze.y, mitte.y, wurzel.y, oben.y));
    c.note(&format!("C-5: ausgebrannt, ihr Heck liegt {:.0} m hinter ihr, unten {tief:.2} m, oben {:.1} m", (ab.transform_point(Vec3::new(-3.0, 3.0, -50.0)) - lage(&s).pos).length(), oben.y));
    Ok(())
}

fn rollen(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene(Art::C5)?;
    let l = lage(&s);
    c.check(l.pos.y.abs() < 0.06 && neigung(&l) < 0.6, || format!("C-5: sie steht auf {:.3} m, {:.1} Grad schief", l.pos.y, neigung(&l)));
    c.check(v(&s).length() < 0.2 && j(&s).boden, || format!("C-5: sie rollt von selbst: {:.2} m/s", v(&s).length()));
    while v(&s).length() < 5.0 && s.takt < 60 * 60 {
        s.tick(&Eingabe { vor: if j(&s).hebel < 0.35 { 1.0 } else { 0.0 }, ..NICHTS });
    }
    // half a circle to the left: how wide
    let (o, k0) = (lage(&s).pos, haltung(&lage(&s))[0]);
    let mut k = 0;
    let mut dreht = 0.0;
    let mut vorher = k0;
    while dreht > -180.0 && k < 60 * 60 {
        let t = v(&s).length();
        s.tick(&Eingabe { seite: -1.0, vor: if t < 5.0 && j(&s).hebel < 0.3 { 1.0 } else if t > 6.0 { -1.0 } else { 0.0 }, ..NICHTS });
        let h = haltung(&lage(&s))[0];
        dreht += game::camera::wrap_angle((h - vorher) * GRAD) / GRAD;
        (vorher, k) = (h, k + 1);
    }
    let d = lage(&s).pos - o;
    let weit = sqrt(d.x * d.x + d.z * d.z);
    c.check(dreht <= -180.0 && weit > 34.0 && weit < 48.0, || format!("C-5: der halbe Kreis ist {weit:.0} m breit, gedreht {dreht:.0} Grad"));
    c.check(neigung(&lage(&s)) < 1.5, || format!("C-5: sie legt sich im Bogen {:.1} Grad", neigung(&lage(&s))));
    // stop, then back by the engines
    lauf(&mut s, 60 * 8, &Eingabe { vor: -1.0, bremse: true, ..NICHTS });
    c.check(v(&s).length() < 0.1, || format!("C-5: gebremst rollt sie mit {:.2} m/s", v(&s).length()));
    let l = lage(&s);
    lauf(&mut s, 60 * 12, &Eingabe { vor: -1.0, ..NICHTS });
    let weg = l.inverse_transform_point(lage(&s).pos).z;
    let k = p(&s).bau.gelenke.iter().position(|g| g.name == "umkehr innen links").ok_or("umkehr innen links")?;
    c.check(weg < -8.0 && weg > -26.0 && p(&s).gelenke[k] == p(&s).bau.gelenke[k].bis, || format!("C-5: mit der Schubumkehr rollt sie in 12 s {weg:.1} m, die Hülse steht auf {:.2}", p(&s).gelenke[k]));
    lauf(&mut s, 60 * 5, &NICHTS);
    c.check(v(&s).length() < 0.3 && p(&s).gelenke[k] == 0.0, || format!("C-5: nach dem Zurücksetzen {:.2} m/s, die Hülse steht auf {:.2}", v(&s).length(), p(&s).gelenke[k]));
    c.note(&format!("C-5: halber Kreis {weit:.0} m breit, rückwärts {:.1} m in 12 s", -weg));
    c.check(s.panzer_aussteigen(), || String::from("C-5: am Boden kann man nicht aussteigen"));
    // (on foot beside it one is told how to get in, and does)
    lauf(&mut s, 60, &NICHTS);
    let zu = s.hinweis.as_ref().map_or(String::new(), |h| h.text.clone());
    s.tick(&Eingabe { benutzen: true, ..NICHTS });
    c.check(zu == "In die C-5 steigen" && s.panzer().is_some_and(|p| p.bau.art == Art::C5), || format!("C-5: neben ihr bei {:?} heißt es „{zu}“", lage(&s).inverse_transform_point(s.figur.position)));
    Ok(())
}

/// Beside each transport, its doors shut or open, whoever gets out is told how to get in again, and does.
fn daneben(c: &mut Ctx) -> Result<(), String> {
    for art in [Art::A400M, Art::C160, Art::C5, Art::C130J, Art::An26, Art::Il76] {
        for offen in [false, true] {
            let mut s = ebene(art)?;
            let n = art.name();
            if offen {
                s.tick(&Eingabe { auf: true, ..NICHTS });
                lauf(&mut s, 60 * 40, &NICHTS);
            }
            c.check(s.panzer_aussteigen(), || format!("{n}: am Boden kann man nicht aussteigen, Türen offen: {offen}"));
            lauf(&mut s, 60, &NICHTS);
            let zu = s.hinweis.as_ref().map_or(String::new(), |h| h.text.clone());
            let bei = lage(&s).inverse_transform_point(s.figur.position);
            s.tick(&Eingabe { benutzen: true, ..NICHTS });
            c.check(zu == art.hinweis() && s.modus == game2_core::spiel::Modus::ImPanzer, || format!("{n}: neben ihr bei {bei:?}, Türen offen: {offen}, heißt es „{zu}“"));
        }
    }
    Ok(())
}

/// so much aboard as if it had been loaded
fn zuladen(s: &mut Spiel, kg: f64) {
    if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.first_mut()) {
        p.zuladung = kg;
    }
}

fn starten(c: &mut Ctx) -> Result<(), String> {
    for (kg, hoechstens) in [(0.0, 1000.0), (120_000.0, 1600.0)] {
        let mut s = ebene(Art::C5)?;
        zuladen(&mut s, kg);
        let o = lage(&s).pos;
        let mut tief = f64::INFINITY;
        while j(&s).boden && s.takt < 60 * 120 {
            let hoch = if v(&s).length() > 58.0 { 8.0 } else { 0.0 };
            zeigen(&mut s, 0.0, hoch);
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
            tief = tief.min(heck(&lage(&s)));
        }
        let (weg, tempo) = ((lage(&s).pos - o).length(), v(&s).length());
        for _ in 0..60 * 3 {
            zeigen(&mut s, 0.0, 8.0);
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
            tief = tief.min(heck(&lage(&s)));
        }
        let mut k = 0;
        while j(&s).fahrwerk > 0.0 && k < 60 * 30 {
            zeigen(&mut s, 0.0, 6.0);
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
            k += 1;
        }
        c.check(weg < hoechstens && !j(&s).boden, || format!("C-5 mit {kg} kg: Start nach {weg:.0} m"));
        c.check(tief > 0.10, || format!("C-5 mit {kg} kg: das Heck kommt beim Start auf {tief:.2} m an die Bahn"));
        c.check(j(&s).fahrwerk == 0.0 && lage(&s).pos.y > 25.0, || format!("C-5 mit {kg} kg: nach {} s {:.0} m hoch, Fahrwerk {:.1}", 3 + k / 60, lage(&s).pos.y, j(&s).fahrwerk));
        let hoch = lage(&s).pos.y;
        // round and down again with the help
        let mut steigt = 0;
        while (lage(&s).pos.y < 250.0 || v(&s).length() > 100.0) && steigt < 60 * 120 {
            let hoch = (atan2(265.0 - lage(&s).pos.y, 600.0) / GRAD).clamp(-3.0, 7.0);
            zeigen(&mut s, 0.0, hoch);
            let schnell = v(&s).length();
            s.tick(&Eingabe { vor: if schnell > 100.0 { -1.0 } else if schnell < 85.0 { 1.0 } else { 0.0 }, ..NICHTS });
            steigt += 1;
        }
        s.tick(&Eingabe { arbeit: true, ..NICHTS });
        let z0 = lage(&s).pos.z - 6000.0;
        let (mut k, mut sinkt, mut unten) = (0, 0.0, f64::INFINITY);
        while !j(&s).boden && k < 60 * 150 {
            let l = lage(&s).pos;
            zeigen(&mut s, 0.0, atan2(((l.z - z0 - 400.0) * 0.0524).min(262.0) - l.y, 400.0) / GRAD);
            sinkt = v(&s).y;
            s.tick(&NICHTS);
            unten = unten.min(heck(&lage(&s)));
            k += 1;
        }
        let (auf, t) = (lage(&s).pos, v(&s).length());
        let mut kehrt = 0.0f64;
        while v(&s).length() > 0.4 && k < 60 * 260 {
            zeigen(&mut s, 0.0, 0.0);
            let seit = (lage(&s).pos - auf).length();
            s.tick(&Eingabe { bremse: seit > 100.0, vor: -1.0, ..NICHTS });
            kehrt = kehrt.max(j(&s).schubumkehr);
            unten = unten.min(heck(&lage(&s)));
            k += 1;
        }
        let aus = (lage(&s).pos - auf).length();
        c.check(j(&s).boden && p(&s).schaden.struktur > 0.99 && sinkt > -3.0, || format!("C-5 mit {kg} kg: die Landung misslingt: sinkt {:.1} m/s, {:.0} %", -sinkt, 100.0 * p(&s).schaden.struktur));
        c.check(unten > 0.0, || format!("C-5 mit {kg} kg: das Heck kommt bei der Landung auf {unten:.2} m an die Bahn"));
        c.check(aus < 1100.0 && kehrt == 1.0, || format!("C-5 mit {kg} kg: sie rollt {aus:.0} m aus, Schubumkehr {kehrt:.1}"));
        c.note(&format!("C-5 mit {:.0} t: Start nach {weg:.0} m mit {tempo:.0} m/s, Heck {tief:.2} m, dann {hoch:.0} m; Landung mit {t:.0} m/s, sinkt {:.1} m/s, Heck {unten:.2} m, rollt {aus:.0} m", kg / 1000.0, -sinkt));
    }
    Ok(())
}

/// the values of its joints that open, by name
fn wert(s: &Spiel, n: &str) -> f64 {
    let Some(p) = s.gefecht.as_ref().and_then(|g| g.panzer.first()) else { return -1.0 };
    p.bau.gelenke.iter().zip(&p.gelenke).find(|(g, _)| g.name == n).map_or(-1.0, |(g, w)| (w - g.ruhe) / (g.bis - g.ruhe))
}

fn bereit(s: &Spiel) -> bool {
    s.gefecht.as_ref().is_some_and(|g| g.panzer[0].ladebereit(&s.sim))
}

/// opened, and waited until one can drive in
fn auf(s: &mut Spiel) -> u32 {
    s.tick(&Eingabe { auf: true, ..NICHTS });
    let mut k = 1;
    while !bereit(s) && k < 60 * 40 {
        s.tick(&NICHTS);
        k += 1;
    }
    k
}

fn kniet(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene(Art::C5)?;
    let oben = lage(&s).pos.y;
    s.tick(&Eingabe { auf: true, ..NICHTS });
    let (mut k, mut falsch) = (0, 0);
    while !bereit(&s) && k < 60 * 40 {
        s.tick(&NICHTS);
        // (no ramp moves before both doors at its end are wide open)
        let tore = wert(&s, "bugtor").min(wert(&s, "heckklappe links")).min(wert(&s, "heckklappe rechts"));
        falsch += u32::from(tore < 1.0 && wert(&s, "heckrampe").max(wert(&s, "bugrampe")).max(j(&s).kniet()) > 0.0);
        k += 1;
    }
    let l = lage(&s);
    c.check(falsch == 0 && bereit(&s), || format!("C-5: {falsch} Schritte lang bewegen sich Rampen vor den Toren, bereit {}", bereit(&s)));
    c.check((oben - l.pos.y - 1.15).abs() < 0.04 && neigung(&l) < 0.4, || format!("C-5: sie kniet {:.3} m tief, {:.2} Grad schief", oben - l.pos.y, neigung(&l)));
    // (the ramps' ends lie on the ground)
    for (z, w) in [(-16.0f64, -1.0f64), (21.0, 1.0)] {
        let fuss = l.transform_point(Vec3::new(0.0, 2.55 - 7.0 * physics::math::sin(11.5 * GRAD), z + w * 7.0 * physics::math::cos(11.5 * GRAD)));
        c.check(fuss.y.abs() < 0.09, || format!("C-5: das Ende der Rampe bei z = {z} liegt {:.2} m über dem Platz", fuss.y));
    }
    let bein = p(&s).bau.gelenke.iter().position(|g| g.name == "bein hinten links").ok_or("bein hinten links")?;
    c.check((p(&s).gelenke[bein] - 1.15).abs() < 1e-9, || format!("C-5: das Bein steht auf {:.2}", p(&s).gelenke[bein]));
    c.note(&format!("C-5: kniet in {:.0} s {:.2} m tief", k as f64 * DT, oben - l.pos.y));
    // while it kneels it does not move
    lauf(&mut s, 60 * 5, &Eingabe { vor: 1.0, ..NICHTS });
    c.check((lage(&s).pos - l.pos).length() < 0.05, || format!("C-5: kniend rollt sie {:.2} m", (lage(&s).pos - l.pos).length()));
    lauf(&mut s, 60 * 2, &Eingabe { vor: -1.0, ..NICHTS });
    // shut: the ramps first
    s.tick(&Eingabe { auf: true, ..NICHTS });
    let mut falsch = 0;
    for _ in 0..60 * 30 {
        s.tick(&NICHTS);
        falsch += u32::from(wert(&s, "heckrampe").max(wert(&s, "bugrampe")) > 0.0 && wert(&s, "bugtor").min(wert(&s, "heckklappe links")) < 1.0);
    }
    let zu = p(&s).bau.gelenke.iter().zip(&p(&s).gelenke).all(|(g, w)| g.nutzen != Nutzen::Auf || *w == g.ruhe);
    c.check(falsch == 0 && zu && (lage(&s).pos.y - oben).abs() < 0.03, || format!("C-5: beim Schließen {falsch} Schritte in falscher Folge, zu {zu}, Höhe {:.3}", lage(&s).pos.y - oben));
    let (weg, _, _) = anlauf(&mut s, false);
    c.check(weg > 0.0, || String::from("C-5: nach dem Laden startet sie nicht"));
    Ok(())
}

/// the underside of the tail over the open ramp and behind it (z, y of the plane's frame: c5_laderaum.jfs heckraum, c5_form.jfs KONUS)
const BAUCH: [[f64; 2]; 9] = [[-41.0, 7.62], [-39.0, 7.06], [-37.0, 6.56], [-35.0, 6.12], [-33.2, 5.78], [-31.6, 5.50], [-31.5, 5.53], [-31.4, 5.97], [-16.0, 6.77]];

/// the camera is in the tail's shell
fn im_heck(s: &Spiel, l: &Iso) -> bool {
    let q = l.inverse_transform_point(s.ansicht().eye);
    BAUCH.windows(2).find(|w| (w[0][0]..w[1][0]).contains(&q.z)).is_some_and(|w| {
        let y = w[0][1] + (w[1][1] - w[0][1]) * (q.z - w[0][0]) / (w[1][0] - w[0][0]);
        q.x.abs() < 1.4 && q.y > y && q.y < 9.0
    })
}

/// the player's vehicle straight ahead along the plane's axis, at a place across it, until its middle is there (z in the plane's frame)
fn hinein(s: &mut Spiel, l: &Iso, x: f64, bis: f64) -> Vec3 {
    for _ in 0..60 * 60 {
        let i = lage(s);
        let q = l.inverse_transform_point(i.pos);
        if q.z > bis {
            break;
        }
        let vorn = l.rot.inverse_rotate(i.rot.rotate(Vec3::new(0.0, 0.0, 1.0)));
        // (x is to the left: too far left it steers right)
        let ab = 0.5 * (q.x - x) + 2.2 * vorn.x;
        let t = p(s).tempo(&s.sim);
        s.tick(&Eingabe { vor: if t < 4.5 { 1.0 } else { 0.0 }, seite: ab.clamp(-1.0, 1.0), ..NICHTS });
    }
    for _ in 0..90 {
        s.tick(&Eingabe { bremse: true, ..NICHTS });
    }
    l.inverse_transform_point(lage(s).pos)
}

/// another vehicle behind the tail of the plane on the plain, looking into it; the player gets in
fn dahinter(s: &mut Spiel, art: Art) -> Result<usize, String> {
    let nr = s.gefecht.as_ref().map_or(0, |g| g.panzer.len());
    let o = (Vec3::new(XJ, 0.05, 40.0), 0.0);
    s.panzer_dazu(art, o, o);
    s.benutzen(&format!("panzer:{nr}"));
    if s.gefecht.as_ref().is_none_or(|g| g.mein != nr) {
        return Err(format!("in {} kommt man nicht hinein", art.name()));
    }
    Ok(nr)
}

fn durch(c: &mut Ctx) -> Result<(), String> {
    // ---- in at the tail, out at the nose: wheels, tracks, the lorry, the heaviest
    for art in [Art::Jeep, Art::LkwHx, Art::Leopard, Art::Dachs] {
        let mut s = ebene(Art::C5)?;
        auf(&mut s);
        let l = lage(&s);
        dahinter(&mut s, art)?;
        let hier = hinein(&mut s, &l, 0.0, 44.0);
        c.check(hier.z > 43.0 && lage(&s).pos.y.abs() < 0.1 && hier.x.abs() < 1.2 && p(&s).schaden.struktur > 0.999, || format!("C-5: {} kommt nicht hindurch, es steht bei {hier:?}", art.name()));
    }
    // ---- on the way up one sees the vehicle, not the tail from inside
    for art in [Art::Jeep, Art::LkwHx, Art::Stapler] {
        let mut s = ebene(Art::C5)?;
        auf(&mut s);
        let l = lage(&s);
        dahinter(&mut s, art)?;
        s.kamera.yaw = 0.0;
        s.kamera_setzen();
        let (mut blind, mut kurz) = (0, (f64::INFINITY, 0));
        for z in 0..48 {
            hinein(&mut s, &l, 0.0, -38.0 + z as f64);
            blind += i32::from(im_heck(&s, &l));
            if s.kamera_abstand < kurz.0 {
                kurz = (s.kamera_abstand, z - 38);
            }
        }
        c.check(blind == 0 && kurz.0 > 5.0, || format!("C-5: hinter {} ist der Blick an {blind} von 48 Stellen im Heck, der Arm nur {:.1} m lang bei z = {}", art.name(), kurz.0, kurz.1));
    }
    // ---- three behind one another, two cars side by side, off with them
    let mut s = ebene(Art::C5)?;
    auf(&mut s);
    let l = lage(&s);
    let reihe = [(Art::Leopard, 0.0, 12.2), (Art::LkwHx, 0.0, 3.1), (Art::Jeep, 1.35, -4.4), (Art::Hmmwv, -1.25, -4.4), (Art::Bradley, 0.0, -11.6)];
    let mut masse = 0.0;
    for (art, x, z) in reihe {
        dahinter(&mut s, art)?;
        let hier = hinein(&mut s, &l, x, z);
        if s.gefecht.as_ref().and_then(|g| g.ladewechsel(&s.sim)) != Some(0) {
            return Err(format!("C-5: {} kann bei {hier:?} nicht gesichert werden", art.name()));
        }
        s.tick(&Eingabe { kuppeln: true, ..NICHTS });
        masse += art.werte().masse;
        c.check(p(&s).bau.art == Art::C5 && p(&s).zuladung == masse, || format!("C-5: mit {} sind {} kg an Bord", art.name(), p(&s).zuladung));
    }
    let lagen = |s: &Spiel| -> Vec<Vec3> { s.gefecht.as_ref().map_or(Vec::new(), |g| { let t = g.panzer[0].lage(&s.sim); g.panzer[1..].iter().map(|p| t.inverse_transform_point(p.lage(&s.sim).pos)).collect() }) };
    let vorher = lagen(&s);
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 24, &NICHTS);
    let (weg, tempo, _) = anlauf(&mut s, false);
    lauf(&mut s, 60 * 8, &NICHTS);
    let ruhig = lagen(&s).iter().zip(&vorher).all(|(a, b)| (*a - *b).length() < 0.001);
    c.check(weg > 0.0 && weg < 1700.0 && ruhig && !j(&s).boden, || format!("C-5: mit {masse} kg Start nach {weg:.0} m, verrutscht {}", !ruhig));
    c.note(&format!("C-5: {} Fahrzeuge, {:.1} t, Start nach {weg:.0} m mit {tempo:.0} m/s", reihe.len(), masse / 1000.0));
    // ---- out again ahead: the first one through the nose
    let mut s = ebene(Art::C5)?;
    auf(&mut s);
    let l = lage(&s);
    for (art, z) in [(Art::Jeep, 12.0), (Art::Hmmwv, 2.0)] {
        dahinter(&mut s, art)?;
        hinein(&mut s, &l, 0.0, z);
        s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    }
    s.benutzen("panzer:1");
    let hier = hinein(&mut s, &l, 0.0, 44.0);
    c.check(p(&s).bau.art == Art::Jeep && hier.z > 43.0 && s.gefecht.as_ref().is_some_and(|g| g.panzer[0].zuladung == Art::Hmmwv.werte().masse), || format!("C-5: durch den Bug hinaus steht der Wolf bei {hier:?}"));
    // ---- what does not go in: too much, too high, too wide
    let b = |a: Art| Bauart::lesen(a);
    c.check(C5.grund(&b(Art::Leopard)?, 0.0).is_none() && C5.grund(&b(Art::Leopard)?, C5.nutzlast - 40_000.0).is_some_and(|g| matches!(g, Grund::Voll(..))), || String::from("C-5: ein Leopard passt, zu zwei schweren dazu nicht"));
    let mut hoch = b(Art::Jeep)?;
    hoch.halb.y = 3.4;
    let mut breit = b(Art::Jeep)?;
    breit.halb.x = 3.0;
    let mut schwer = b(Art::Jeep)?;
    schwer.w.masse = 128_000.0;
    c.check(matches!(C5.grund(&hoch, 0.0), Some(Grund::Hoch(..))) && matches!(C5.grund(&breit, 0.0), Some(Grund::Breit(..))) && matches!(C5.grund(&schwer, 0.0), Some(Grund::Schwer(..))), || String::from("C-5: zu hoch, zu breit oder zu schwer geht hinein"));
    Ok(())
}

fn platz(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // ---- its apron and where it turns: level, of concrete; no tree, no building where its wings go
    let mut schief = 0.0f64;
    let mut ohne = 0;
    for f in &flugplatz::flaechen()[6..] {
        let (nx, nz) = (((f[2] - f[0]) / 4.0) as i64, ((f[3] - f[1]) / 4.0) as i64);
        for k in 1..nz {
            for i in 1..nx {
                let (x, z) = (f[0] + (f[2] - f[0]) * i as f64 / nx as f64, f[1] + (f[3] - f[1]) * k as f64 / nz as f64);
                schief = schief.max((g.hoehe(x, z) - PLATZ_Y).abs());
                ohne += u32::from(!g.beton_da(x, z));
            }
        }
    }
    c.check(schief < 0.02 && ohne == 0, || format!("schweres Vorfeld: {schief:.2} m uneben, an {ohne} Stellen kein Beton"));
    let weg: Vec<[f64; 2]> = (0..=24).map(|k| [SCHWER_STAND[0], SCHWER_STAND[1] - 3.0 * k as f64]).chain((0..=40).map(|k| [SCHWER_STAND[0] - 4.0 * k as f64, SCHWER_QUER])).chain((0..=180).map(|k| [BAHN_X, BAHN_Z[0] + 10.0 * k as f64])).chain((0..=8).map(|k| [BAHN_X - 40.0, BAHN_Z[0] + 10.0 * k as f64])).chain((0..=8).map(|k| [BAHN_X - 40.0, BAHN_Z[1] - 10.0 * k as f64])).collect();
    let nah = |o: Vec3, r: f64| weg.iter().any(|w| (o.x - w[0]).abs() < 36.0 + r && (o.z - w[1]).abs() < 36.0 + r);
    let b: Vec<Vec3> = g.baeume.iter().filter(|b| nah(b.ort, 0.0)).map(|b| b.ort).collect();
    let h: Vec<&str> = g.bauten.iter().filter(|b| nah(b.ort, 2.0)).map(|b| b.art).collect();
    c.check(b.is_empty() && h.is_empty(), || format!("{} Bäume ({:?}) und {h:?} im Weg der C-5", b.len(), b.first()));
    // ---- off its stand, to the runway, up
    let mut s = am_platz(Art::C5, g)?;
    c.check((lage(&s).pos - Vec3::new(SCHWER_STAND[0], PLATZ_Y, SCHWER_STAND[1])).length() < 0.6, || format!("C-5 steht nicht auf ihrem Platz: {:?}", lage(&s).pos));
    let nr = s.gefecht.as_ref().map_or(0, |g| g.mein);
    let andere: Vec<Vec3> = s.gefecht.as_ref().map_or(Vec::new(), |g| g.panzer.iter().filter(|p| p.nr != nr).map(|p| p.lage(&s.sim).pos).collect());
    lauf(&mut s, 60 * 6, &NICHTS);
    let mut da = true;
    let mut fluegel = f64::INFINITY;
    for (x, z, tempo, nah) in [(-960.0, 124.0, 5.0, 5.0), (-986.0, SCHWER_QUER, 5.0, 8.0), (-1086.0, SCHWER_QUER, 7.0, 8.0), (BAHN_X, 72.0, 5.0, 8.0), (BAHN_X, -880.0, 30.0, 40.0), (-1121.0, -914.0, 6.0, 10.0), (-1150.0, -962.0, 5.0, 14.0), (-1158.0, -930.0, 5.0, 14.0), (-1130.0, -880.0, 5.0, 14.0), (BAHN_X, -820.0, 6.0, 12.0)] {
        da &= rollen_nach(&mut s, x, z, tempo, nah);
        let l = lage(&s);
        for sp in [33.9, -33.9] {
            let q = l.transform_point(Vec3::new(sp, 6.05, -9.4));
            fluegel = fluegel.min(andere.iter().map(|a| sqrt((a.x - q.x) * (a.x - q.x) + (a.z - q.z) * (a.z - q.z))).fold(f64::INFINITY, f64::min));
        }
    }
    let l = lage(&s);
    let k = haltung(&l)[0].abs();
    c.check(da && p(&s).schaden.struktur > 0.999 && (l.pos.x - BAHN_X).abs() < 14.0 && k > 165.0, || format!("C-5: sie kommt nicht zur Startbahn und herum: {:.0}, {:.0}, Kurs {k:.0}", l.pos.x, l.pos.z));
    c.check(fluegel > 12.0, || format!("C-5: ihr Flügel kommt beim Rollen auf {fluegel:.0} m an andere"));
    let z0 = lage(&s).pos.z;
    while !p(&s).zerstoert() && j(&s).boden && lage(&s).pos.z < BAHN_Z[1] {
        let o = lage(&s).pos;
        let hoch = if v(&s).length() > 58.0 { 8.0 } else { 0.0 };
        zeigen(&mut s, 180.0 + ((o.x - BAHN_X) * 0.15).clamp(-4.0, 4.0), hoch);
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
    }
    let weg = lage(&s).pos.z - z0;
    for _ in 0..60 * 10 {
        zeigen(&mut s, 180.0, 8.0);
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
    }
    c.check(!p(&s).zerstoert() && !j(&s).boden && weg < 1000.0 && lage(&s).pos.y > PLATZ_Y + 40.0, || format!("C-5: vom Platz Start nach {weg:.0} m, dann {:.0} m hoch", lage(&s).pos.y - PLATZ_Y));
    c.note(&format!("C-5: vom Vorfeld zur Bahn, an ihrem Ende gewendet, Start nach {weg:.0} m, Flügel nie näher als {fluegel:.0} m an anderen"));
    Ok(())
}
