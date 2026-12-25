// bild_drohnen -- (Munster) the small drones that are set up (game2_core drohnenkiste.rs): each stand with its drone, the open box beside it, drawn
// as the loads are (bild_ladung.rs); and the outline of a place before it is set up

use alloc::string::String;
use alloc::vec::Vec;

use game2_core::drohnenflug::{self, An, Modell};
use game2_core::drohnenkiste::{Arbeit, ARTEN, AUFBAU};
use game2_core::spiel::Spiel;
use physics::Vec3;

use crate::bild_ladung::Lage;
use crate::hud::{Blick, Hud, Schrift, GRUEN, HELL, ROT};
use crate::texte::t;

// The kinds in the order of `stand`'s numbers: the ten stands (drohnenflug.rs ARTEN), the eight open boxes, then for each of the ten the drone
// itself and its joints that move.

/// the open boxes' models (their names without munster_)
pub fn kisten() -> Vec<String> {
    ARTEN.iter().map(|a| alloc::format!("drohnenkiste_{}_offen", a.art)).collect()
}

/// which piece a part of a drone's model belongs to, by its name: 0 the stand, 1 the drone, 2 .. its joints that move, then its loads (the
/// bombs under the TB2's wings: each its own piece, the pylons and their locks stay with the drone)
pub fn wohin(m: &Modell) -> impl Fn(&str) -> usize + Send + Sync + 'static {
    let mut namen: Vec<(String, usize)> = m.bewegte().enumerate().map(|(k, i)| (alloc::format!("gelenk {} ", m.gelenke[i].name), 2 + k)).collect();
    namen.extend(m.gelenke.iter().filter(|g| g.an == An::Start).map(|g| (alloc::format!("gelenk {} ", g.name), 0)));
    namen.push((String::from("start"), 0));
    let basis = 2 + m.bewegte().count();
    let lasten = m.lasten;
    move |n: &str| {
        // ("rumpf last koerper 1", "last flossen 1", ...: the body of a bomb)
        if lasten > 0 {
            if let Some(r) = n.strip_prefix("rumpf last ") {
                let mut w = r.split_whitespace();
                let (teil, k) = (w.next().unwrap_or(""), w.next().and_then(|k| k.parse::<usize>().ok()));
                if matches!(teil, "koerper" | "fugen" | "band" | "flossen" | "sicherung") {
                    if let Some(k) = k.filter(|k| (1..=lasten).contains(k)) {
                        return basis + k - 1;
                    }
                }
            }
        }
        namen.iter().find(|x| n.starts_with(&x.0)).map_or(1, |x| x.1)
    }
}

pub fn stand(s: &Spiel) -> Vec<Lage> {
    let d = &s.drohnen;
    let kisten = drohnenflug::ARTEN.len();
    let mut out: Vec<Lage> = d.plaetze.iter().map(|p| ((kisten + p.art) as u8, Some(p.offen), false)).collect();
    let mut ab = Vec::with_capacity(d.modelle.len());
    let mut n = kisten + ARTEN.len();
    for m in &d.modelle {
        ab.push(n);
        n += 1 + m.bewegte().count() + m.lasten;
    }
    let mut teile = Vec::new();
    for g in &d.geraete {
        out.push((g.art as u8, Some(g.stand), false));
        teile.clear();
        g.teile(&d.modelle[g.art], &mut teile);
        out.extend(teile.iter().enumerate().map(|(k, t)| ((ab[g.art] + k) as u8, *t, false)));
    }
    // (the bombs the TB2 has dropped and that still fall: drawn with the piece of the load they were)
    if !d.bomben.is_empty() {
        let art = drohnenflug::TB2;
        let m = &d.modelle[art];
        let basis = ab[art] + 1 + m.bewegte().count();
        for b in &d.bomben {
            out.push(((basis + usize::from(b.platz).min(m.lasten.saturating_sub(1))) as u8, Some(m.last_lage(usize::from(b.platz), b.ort, b.v)), false));
        }
    }
    out
}

/// the outline on the ground: green where the drone can be set up, red where not and why; while it is done, how far that is
pub fn umriss(h: &mut Hud, s: &Spiel, b: &Blick) {
    let [mx, my] = b.mitte();
    if let Some((was, rest)) = s.drohnen.arbeit {
        let (weit, breit) = (1.0 - (rest / AUFBAU).clamp(0.0, 1.0), 220.0);
        let y = my + 0.26 * b.h;
        h.linie([mx - 0.5 * breit, y], [mx + 0.5 * breit, y], 7.0, 0x9010_1410);
        h.linie([mx - 0.5 * breit, y], [mx + (weit - 0.5) * breit, y], 5.0, GRUEN);
        h.text(mx, y - 30.0, &t(match was {
            Arbeit::Aufstellen => "Drohne aufstellen",
            Arbeit::Einpacken(_) => "Drohne einpacken",
            Arbeit::Auflegen(_) => "Drohne auflegen",
        }), Schrift::neu(15.0, HELL).mitte().rand());
    }
    let Some(v) = &s.drohnen.vorschau else { return };
    let farbe = if v.warum.is_some() { ROT } else { GRUEN };
    // (in short pieces: a corner behind the eye takes only its piece away)
    let mut strich = |a: Vec3, c: Vec3, dick: f64| {
        const N: usize = 8;
        let p: Vec<_> = (0..=N).map(|k| b.punkt(a.lerp(c, k as f64 / N as f64))).collect();
        for w in p.windows(2) {
            if let [Some(a), Some(c)] = w {
                h.linie(*a, *c, dick, farbe);
            }
        }
    };
    let e = v.ecken;
    for k in 0..4 {
        strich(e[k], e[(k + 1) % 4], 3.0);
    }
    // ---- an arrow: where the drone's nose will be
    let vorn = (e[2] + e[3]) * 0.5;
    let hinten = (e[0] + e[1]) * 0.5;
    let (d, q) = (vorn - hinten, (e[1] - e[0]).normalize_or_zero());
    let spitze = hinten + d * 0.86;
    strich(hinten + d * 0.30, spitze, 3.0);
    for z in [-1.0, 1.0] {
        strich(spitze, spitze - d.normalize_or_zero() * 0.28 + q * (0.20 * z), 3.0);
    }
    if let Some(w) = v.warum {
        h.text(mx, my + 0.26 * b.h, &t(w), Schrift::neu(15.0, HELL).mitte().rand());
    }
}
