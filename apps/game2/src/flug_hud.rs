// flug_hud -- (Munster) what a helicopter's pilot and gunner see in the middle of the picture (speed, height and climb stand in the corner
// beside the machine: ecken.rs)
//
//   the pilot     the horizon, where the nose points, where the gun and the rockets go, how it drifts over the ground
//   the gunner    the sight in the nose: a bracket in each corner, a cross with a gap, the distance, how the sight stands to the hull
//   outside       the cross in the middle, the gun's and the rockets' marks, the horizon
//   for all       the box around the target of a guided missile, closing in until it is held; what it is in danger of

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::beschuss::{strahl, Ziel};
use game2_core::flug::DECKE;
use game2_core::panzer::{self, Panzer, Platz, Stand, FANG, VORN};
use game2_core::spiel::Spiel;
use game2_core::waffen::Flug;
use physics::math::{atan2, sincos, sqrt};
use physics::Vec3;

use crate::hud::{komma, Blick, Griff, Hud, Schrift, Warnung, GELB, HELL, LEISE, ROT};
use crate::texte::t;

/// the horizon: a line to each side of the middle, its ends turned down (they say where below is)
pub fn horizont(h: &mut Hud, b: &Blick) {
    let flach = Vec3::new(b.sicht.forward.x, 0.0, b.sicht.forward.z).normalize_or_zero();
    let quer = flach.cross(Vec3::Y);
    if flach.dot(b.sicht.forward) < 0.35 {
        return;
    }
    for v in [-1.0, 1.0] {
        if let (Some(p), Some(q), Some(u)) = (b.richtung(flach + quer * (v * 0.20)), b.richtung(flach + quer * (v * 0.40)), b.richtung(flach + quer * (v * 0.40) - Vec3::new(0.0, 0.012, 0.0))) {
            if b.drin(&p) || b.drin(&q) {
                h.striche(&[(p, q), (q, u)], 1.8, 0xE0F4_F1E7);
            }
        }
    }
}

/// where the nose points: two wings and a tail
pub fn nase(h: &mut Hud, b: &Blick, vorn: Vec3) {
    if let Some(q) = b.richtung(vorn).filter(|q| b.frei(q)) {
        h.striche(&[([q[0] - 24.0, q[1]], [q[0] - 8.0, q[1]]), ([q[0] + 8.0, q[1]], [q[0] + 24.0, q[1]]), ([q[0], q[1] - 8.0], [q[0], q[1] - 17.0])], 2.2, HELL);
    }
}

pub fn mitte(h: &mut Hud, s: &Spiel, p: &Panzer, st: &Stand, platz: Platz, b: &Blick) {
    let Some(f) = p.flug.as_ref() else { return };
    let [cx, cy] = b.mitte();
    let v = s.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
    let tempo = sqrt(v.x * v.x + v.z * v.z);
    let ziele: Vec<Ziel> = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
    let vorn = st.lage.rot.rotate(VORN);
    if platz == Platz::Richtschuetze {
        // ---- the corners of the sight's picture, clear of the display's own
        let (bx, by) = ((0.30 * b.w).min(0.5 * b.w - if h.m.klein { 380.0 } else { 430.0 }), 0.33 * b.h);
        let mut v = Vec::new();
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let q = [cx + sx * bx, cy + sy * by];
            v.push((q, [q[0] - sx * 46.0, q[1]]));
            v.push((q, [q[0], q[1] - sy * 46.0]));
        }
        h.striche(&v, 2.2, HELL);
        h.kreuz([cx, cy], 12.0, 64.0);
        let zahl = strahl(&s.sim, &ziele, Some(p.nr), b.sicht.eye, b.sicht.forward, panzer::WEIT).map_or(String::from("– – –"), |x| format!("{} m", (x.t / 5.0 + 0.5) as i64 * 5));
        h.text(cx + 40.0, cy + 48.0, &zahl, Schrift::neu(28.0, HELL).fett().rand());
        let zoom = komma(p.bau.w.zoom[p.stufe], 1);
        h.text(cx + 40.0, cy + 70.0, &format!("{}×", zoom.trim_end_matches(",0").trim_end_matches(".0")), Schrift::neu(17.0, HELL).rand());
        // ---- the sight and the gun in the hull: a small plan of where both point
        let (px, py, r) = (cx - bx + 62.0, cy - by + 62.0, 44.0);
        h.ring([px, py], r, 1.6, LEISE);
        h.striche(&[([px - 6.0, py + 10.0], [px, py - 12.0]), ([px + 6.0, py + 10.0], [px, py - 12.0])], 1.8, LEISE);
        for (w, l, breit, farbe) in [(p.turm, 0.72, 4.5, if f.folgt { LEISE } else { ROT }), (f.visier[0], 1.0, 2.0, GELB)] {
            let (a, c) = sincos(w);
            h.linie([px, py], [px - a * r * l, py - c * r * l], breit, farbe);
        }
    } else {
        horizont(h, b);
        if platz == Platz::Fahrer {
            nase(h, b, vorn);
        }
        // (the middle: what his eye aims at)
        h.kreuz([cx, cy], 7.0, 19.0);
    }
    // ---- where the gun would hit now (red while it cannot follow), where the rockets go
    if !p.waffen.is_empty() {
        let wf = p.waffe();
        if wf.flug == Flug::Geschoss {
            let (m, r) = p.bohrung(&s.sim);
            let weit = strahl(&s.sim, &ziele, Some(p.nr), m, r, panzer::WEIT).map_or(panzer::WEIT, |x| x.t);
            if let Some(q) = b.punkt(m + r * weit).filter(|q| b.frei(q)) {
                h.ring(q, 12.0, 2.2, if f.folgt { GELB } else { ROT });
            }
        } else if wf.flug == Flug::Rakete {
            let d = p.raketen_richtung(&st.lage, b.sicht.forward);
            if let Some(q) = b.punkt(st.lage.pos + Vec3::new(0.0, 1.0, 0.0) + d * 700.0).filter(|q| b.frei(q)) {
                h.kasten(q, 26.0, 0.62, 2.4, GELB);
            }
        }
    }
    ziel_kasten(h, p, &ziele, b);
    // ---- how it drifts over the ground, seen from above: the nose is up
    if platz != Platz::Richtschuetze && tempo > 0.6 && tempo < 22.0 {
        let (sn, cs) = sincos(atan2(vorn.x, vorn.z));
        let (vor, links) = (v.x * sn + v.z * cs, v.x * cs - v.z * sn);
        let q = [cx - links * 2.4, cy - vor * 2.4];
        h.strich([cx, cy], q, 1.8, HELL);
        h.ring(q, 4.0, 1.8, HELL);
    }
}

/// what the pilot has to know now
pub fn warnung(s: &Spiel, p: &Panzer) -> Option<Warnung> {
    let f = p.flug.as_ref()?;
    let v = s.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
    let (text, schlimm) = if f.streift {
        ("Rotor berührt etwas!", true)
    } else if f.luft && !p.traegt() {
        ("Kein Antrieb! Kurz über dem Boden hochziehen.", true)
    } else if f.luft && p.bau.luft.as_ref().is_some_and(|l| l.heckrotor.is_some()) && p.teil(|t| t == game2_core::bauart::Teil::Heckrotor) <= 0.0 {
        ("Heckrotor ausgefallen! Schnell fliegen oder landen.", true)
    } else if f.luft && f.ueber < 12.0 && v.y < -4.0 {
        ("Sinkt zu schnell!", true)
    } else if f.ueber > DECKE - 5.0 {
        ("Höher geht es nicht.", false)
    } else {
        return None;
    };
    Some(Warnung { text: t(text), schlimm })
}

/// the box around what a guided missile would follow: it closes in while the target is held, then it is full
pub fn ziel_kasten(h: &mut Hud, p: &Panzer, ziele: &[Ziel], b: &Blick) {
    let Some((x, zeit)) = p.fang.and_then(|(i, zeit)| ziele.get(i).map(|x| (x, zeit))) else { return };
    let Some(q) = b.punkt(x.wanne_mitte()).filter(|q| b.drin(q)) else { return };
    let u = (zeit / FANG).min(1.0);
    let r = 46.0 - 22.0 * u;
    let farbe = if u >= 1.0 { ROT } else { GELB };
    h.kasten(q, r, if u >= 1.0 { 0.0 } else { 0.55 }, 2.4, farbe);
    // (how far: under the box)
    let weit = (x.wanne_mitte() - b.sicht.eye).length();
    let zahl = if weit < 950.0 { format!("{} m", (weit / 10.0 + 0.5) as i64 * 10) } else { crate::texte::fuell(&t("{} km"), &[komma(weit / 1000.0, 1)]) };
    h.schild(q[0], q[1] - r - 32.0, &zahl, farbe);
}

/// what a helicopter's pilot does first (keys and words for the plate at the bottom)
pub fn boden(p: &Panzer) -> Option<Vec<Griff>> {
    let f = p.flug.as_ref().filter(|f| !f.luft && p.jet().is_none())?;
    Some(alloc::vec![if f.dreht < 0.95 { Griff::neu("", "", "Der Rotor läuft hoch.") } else { Griff::neu("Leertaste", "B", "abheben") }])
}
