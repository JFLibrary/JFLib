// drohnen_hud -- (Munster) what a small drone's camera shows on the hand control (game2_core drohnenflug.rs), in the display's four corners
// (hud.rs, ecken.rs): the camera's frame and cross, how far it is to what lies under it, the vehicles made out, the circle it flies; below left the drone with its battery and its signal, below right its height, its speed and how far it is from its stand.  A weak
// signal brings snow, a broken one nothing else
//
//   mitte     in the picture
//   ecken     the two plates
//   griffe    what the keys do (tasten.rs)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::drohnenflug::{Form, Geraet, Zustand};
use game2_core::fernglas::rund;
use game2_core::spiel::Spiel;
use physics::math::sincos;
use physics::Vec3;

use crate::hud::{blass, komma, Blick, Griff, Hud, Schrift, GELB, GRUEN, HELL, LEISE, OL, OR, ROT};
use crate::texte::t;

/// what it does, in a word or two
fn stand(g: &Geraet) -> &'static str {
    match g.zustand {
        Zustand::Da => "bereit",
        Zustand::Rollt(_) => "rollt zur Startbahn",
        Zustand::RolltHeim(_) => "rollt an ihren Platz",
        Zustand::Start => "startet",
        Zustand::Fliegt if g.kreis.is_some() => "kreist",
        Zustand::Fliegt if g.schnell() < 0.6 => "schwebt",
        Zustand::Fliegt => "fliegt",
        Zustand::Heim => "kommt zurück",
        Zustand::Landet => "landet",
        Zustand::Liegt => "gelandet",
        Zustand::Angriff => "Sturzflug",
        Zustand::Stuerzt => "stürzt ab",
        Zustand::Wrack | Zustand::Weg => "kein Bild",
    }
}

fn weit(m: f64) -> String {
    if m < 995.0 { format!("{} m", ((m / 5.0 + 0.5) as i64) * 5) } else { format!("{} km", komma(m / 1000.0, 1)) }
}

/// how much of the picture is snow (0 .. 1)
fn schnee(g: &Geraet) -> f64 {
    match g.zustand {
        Zustand::Wrack | Zustand::Weg => 1.0,
        Zustand::Stuerzt => (0.25 + 0.3 * g.zeit).min(0.8),
        _ => ((0.42 - g.signal) / 0.42).clamp(0.0, 1.0),
    }
}

pub fn mitte(h: &mut Hud, s: &Spiel, b: &Blick) {
    let Some(g) = s.gesteuerte() else { return };
    let m = b.mitte();
    let a = g.art();
    // ---- the snow: short bars, other ones in each tick
    let k = schnee(g);
    if k > 0.0 {
        if k >= 1.0 {
            h.rechteck(0.0, 0.0, b.w, b.h, 0xFF16_1814);
        }
        let mut z = s.takt.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut wurf = || {
            z ^= z << 13;
            z ^= z >> 7;
            z ^= z << 17;
            (z >> 40) as f64 / 16_777_216.0
        };
        for _ in 0..(20.0 + 190.0 * k) as usize {
            let (x, y, l, grau) = (wurf() * b.w, wurf() * b.h, 8.0 + wurf() * 190.0, (70.0 + 150.0 * wurf()) as u32);
            h.rechteck(x, y, l, 2.0 + 3.0 * k, ((60.0 + 150.0 * k * k) as u32) << 24 | grau << 16 | grau << 8 | grau);
        }
    }
    if matches!(g.zustand, Zustand::Wrack | Zustand::Weg) {
        h.text(m[0], m[1] - 10.0, &t("Kein Signal"), Schrift::neu(30.0, HELL).fett().mitte().rand());
        return;
    }
    // ---- the frame, the cross
    h.kasten(m, 0.30 * b.h, 0.84, 2.0, blass(HELL, 0.75));
    let (innen, aussen) = (12.0, 34.0);
    let v: Vec<_> = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)].map(|(x, y): (f64, f64)| ([m[0] + x * innen, m[1] + y * innen], [m[0] + x * aussen, m[1] + y * aussen])).to_vec();
    h.striche(&v, 1.6, HELL);
    let mut zeile = g.weite.map_or(String::from("– – –"), |x| format!("{} m", rund(x)));
    if a.zoom > 1.0 {
        zeile = format!("{zeile}   ·   {}×", komma(g.zoom, usize::from(g.zoom < 9.95)));
    }
    h.text(m[0], m[1] + 0.30 * b.h - 14.0, &zeile, Schrift::neu(20.0, HELL).fett().mitte().rand());
    // ---- the circle it flies about
    if let (Some((o, r, _)), Some(k)) = (g.kreis.filter(|_| matches!(g.zustand, Zustand::Fliegt | Zustand::Start)), &s.karte) {
        let auf = |x: f64, z: f64| Vec3::new(x, k.hoehe(x, z) + 0.4, z);
        let r = g.radius(r);
        const N: usize = 48;
        let p: Vec<_> = (0..=N).map(|i| {
            let (sn, cs) = sincos(i as f64 * core::f64::consts::TAU / N as f64);
            b.punkt(auf(o[0] + sn * r, o[1] + cs * r))
        }).collect();
        for w in p.windows(2).step_by(2) {
            if let [Some(p), Some(q)] = w {
                h.linie(*p, *q, 1.6, blass(GRUEN, 0.7));
            }
        }
        if let Some(q) = b.punkt(auf(o[0], o[1])).filter(|q| b.drin(q)) {
            h.ring(q, 6.0, 1.8, GRUEN);
        }
    }
    // ---- the vehicles made out
    if let Some(gefecht) = &s.gefecht {
        for p in g.erkannt().filter_map(|i| gefecht.panzer.get(i)) {
            let l = p.lage(&s.sim);
            let oben = Vec3::new(l.pos.x, l.pos.y + 2.0 * p.bau.halb.y + 1.0, l.pos.z);
            let Some(q) = b.punkt(oben).filter(|q| b.frei(q)) else { continue };
            h.pfeil([q[0], q[1] - 8.0], 7.0, core::f64::consts::PI, GELB);
            h.schild(q[0], q[1] - 44.0, &t(p.bau.art.name()), GELB);
        }
    }
}

pub fn ecken(h: &mut Hud, s: &Spiel) {
    let Some(g) = s.gesteuerte() else { return };
    let a = g.art();
    let m = h.m;
    // (a bomber has a third line: its bombs)
    let (b, hoch) = (if m.klein { 300.0 } else { 336.0 }, if a.bomben > 0 { 160.0 } else { 132.0 });
    let y = m.h - m.rand() - hoch;
    // ---- the drone, its battery, its signal
    let x = m.rand();
    h.platte(x, y, b, hoch, OR, 0.8);
    h.text_in(x + 18.0, y + 31.0, &t(a.name), b - 36.0, Schrift::neu(22.0, HELL).fett());
    let farbe = match g.zustand {
        Zustand::Stuerzt | Zustand::Wrack | Zustand::Weg => ROT,
        Zustand::Heim | Zustand::Landet => GELB,
        _ => LEISE,
    };
    h.text_in(x + 18.0, y + 54.0, &t(stand(g)), b - 36.0, Schrift::neu(16.0, farbe));
    let voll = g.ladung();
    let farbe = if voll < 0.12 { ROT } else if voll < 0.28 { GELB } else { GRUEN };
    let zeit = g.akku.max(0.0) as i64;
    let mut zeilen = alloc::vec![
        ("Akku", voll, farbe, format!("{}:{:02}", zeit / 60, zeit % 60)),
        ("Funk", g.signal, if g.signal < 0.2 { ROT } else if g.signal < 0.42 { GELB } else { GRUEN }, format!("{} %", (100.0 * g.signal + 0.5) as i64)),
    ];
    if a.bomben > 0 {
        zeilen.push(("Bomben", g.bomben as f64 / a.bomben as f64, if g.bomben > 0 { GELB } else { ROT }, format!("{} / {}", g.bomben, a.bomben)));
    }
    for (i, (was, anteil, farbe, wert)) in zeilen.into_iter().enumerate() {
        let y = y + 82.0 + 28.0 * i as f64;
        h.text(x + 18.0, y, &t(was), Schrift::neu(16.0, LEISE));
        h.balken(x + 84.0, y - 10.0, b - 176.0, 9.0, anteil, farbe);
        h.text(x + b - 18.0, y, &wert, Schrift::neu(16.0, HELL).rechts());
    }
    // ---- where it is
    let x = m.w - m.rand() - b;
    h.platte(x, y, b, hoch, OL, 0.8);
    h.rechteck(x + b - 5.0, y, 5.0, hoch, GELB);
    let boden = s.karte.as_ref().map_or(0.0, |k| k.hoehe(g.ort.x, g.ort.z));
    let d = g.ort - g.stand.pos;
    let fern = physics::math::sqrt(d.x * d.x + d.z * d.z);
    let werte = [("Höhe", format!("{} m", (g.ort.y - boden).max(0.0) as i64)), ("Tempo", format!("{} km/h", (3.6 * g.schnell() + 0.5) as i64)), ("bis zum Platz", weit(fern))];
    for (i, (was, wert)) in werte.into_iter().enumerate() {
        let y = y + 34.0 + 37.0 * i as f64;
        h.text(x + 18.0, y, &t(was), Schrift::neu(16.0, LEISE));
        h.text(x + b - 22.0, y, &wert, Schrift::neu(24.0, HELL).fett().rechts());
    }
}

/// a sentence over the keys: what is dangerous
pub fn warnung(g: &Geraet) -> Option<String> {
    let bleibt = g.in_der_luft() && !matches!(g.zustand, Zustand::Stuerzt);
    if bleibt && g.signal < 0.2 {
        Some(t("Funk schwach: höher oder näher an den Platz"))
    } else {
        None
    }
}

/// (kurz, alle) what the keys do with this drone
pub fn griffe(g: &Geraet) -> (Vec<Griff>, Vec<Griff>) {
    let a = g.art();
    let ab = Griff::neu("E", "A", "Steuerung abgeben");
    let hoch = Griff::neu("Leertaste Umschalt", "", "steigen, sinken");
    let heim = Griff::neu("R", "X", "zurückholen");
    let zoom = Griff::neu("maus-rad", "", "Zoom");
    let bombe = Griff::neu("maus-r", "LB", "Bombe abwerfen");
    let (kurz, mehr): (Vec<Griff>, Vec<Griff>) = match a.form {
        Form::Schwebt => (alloc::vec![Griff::neu("W A S D", "LS", "fliegen"), hoch, zoom, heim, ab], alloc::vec![Griff::neu("maus", "RS", "drehen, Kamera neigen")]),
        Form::Wendig => (alloc::vec![Griff::neu("W A S D", "LS", "fliegen"), Griff::neu("maus", "RS", "lenken"), hoch, heim, ab], alloc::vec![Griff::wort(t("Sie fliegt, wohin die Kamera zeigt.")), Griff::wort(t("Vor Hindernissen hält sie nicht an.")), Griff::wort(t("Bei einem Aufschlag geht ihr Sprengkopf hoch."))]),
        _ => {
            let mut kurz = alloc::vec![Griff::neu("maus-l", "RT", if a.spreng.is_some() { "Ziel angreifen" } else { "dort kreisen" }), zoom, hoch, heim, ab];
            if a.bomben > 0 {
                kurz.insert(1, bombe);
            }
            let mut mehr = alloc::vec![Griff::neu("maus", "RS", "Kamera"), Griff::neu("W S", "", "schneller, langsamer"), Griff::neu("A D", "", "von Hand kurven"), Griff::wort(t("Ohne Tasten kreist sie von selbst."))];
            if a.spreng.is_some() {
                // (a kamikaze plane: the left button is its attack)
                mehr.push(Griff::wort(t("Sie stürzt auf das Ziel im Bild.")));
                mehr.push(Griff::wort(t("Bei einem Aufschlag geht ihr Sprengkopf hoch.")));
            }
            (kurz, mehr)
        }
    };
    let alle = kurz.iter().cloned().chain(mehr).collect();
    (kurz, alle)
}
