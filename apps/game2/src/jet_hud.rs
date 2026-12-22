// jet_hud -- (Munster) what a jet's pilot has before his eyes, in the cockpit's glass and outside (panzer_hud.rs draws the plates around it)
//
//   flying        the mark he leads with the mouse, where the nose points, where he is going; the horizon and (in the cockpit) its ladder; speed,
//                 Mach, g, throttle on the left; the height over the sea and over the ground, the climb on the right
//   weapons       the box round what is held, how far it is, whether it is in reach; for the gun where a target in the air has to be met; for a
//                 bomb without a target the line down to where it would fall
//   landing       where the airfield is; with the help on (B) gates along the glide path to the touch down point, how far beside it one is
//   warnings      the ground comes near, too slow, the gear, an engine, fire, the edge of the air

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Teil;
use game2_core::beschuss::Ziel;
use game2_core::flugplatz::{self, BAHN_B};
use game2_core::jet::{Jet, NACHBRENNER, VOLL};
use game2_core::panzer::{Panzer, Platz, Stand, FANG, VORN};
use game2_core::spiel::Spiel;
use physics::math::{clamp, sincos};
use physics::Vec3;
use ui::*;

use crate::flug_hud::{wort, ziel_kasten, GRUEN, MATT, ROT, WARM};
use crate::panzer_hud::{kompass, Stift};
use crate::texte::{fuell, t};

const GRAD: f64 = core::f64::consts::PI / 180.0;
const DUNKEL: u32 = 0x7000_0000;

/// the projection of a place and of a direction into the window
struct Blick<'a> {
    sicht: &'a game::View,
    k: f64,
    mitte: [f64; 2],
    gross: [f64; 2],
}

impl Blick<'_> {
    fn punkt(&self, q: Vec3) -> Option<[f64; 2]> {
        let d = q - self.sicht.eye;
        let z = d.dot(self.sicht.forward);
        (z > 0.5).then(|| [self.mitte[0] + d.dot(self.sicht.right()) * self.k / z, self.mitte[1] - d.dot(self.sicht.up) * self.k / z])
    }

    fn richtung(&self, d: Vec3) -> Option<[f64; 2]> {
        self.punkt(self.sicht.eye + d * 4000.0)
    }

    fn drin(&self, q: &[f64; 2]) -> bool {
        q[0] > 0.0 && q[0] < self.gross[0] && q[1] > 0.0 && q[1] < self.gross[1]
    }
}

/// a line with a dark edge: read before the sky and the woods
fn strich(z: &mut Stift, a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32) {
    z.linie(a, b, breit + 2.2, DUNKEL);
    z.linie(a, b, breit, farbe);
}

fn ring(z: &mut Stift, m: [f64; 2], r: f64, breit: f64, farbe: u32) {
    z.kreis(m, r, breit + 2.2, DUNKEL);
    z.kreis(m, r, breit, farbe);
}

/// a number of tens of metres and the like
fn rund(v: f64, auf: f64) -> i64 {
    let n = v / auf;
    (if n < 0.0 { n - 0.5 } else { n + 0.5 }) as i64 * auf as i64
}

pub fn komma(v: f64, stellen: usize) -> String {
    let s = format!("{v:.stellen$}");
    if ui::i18n::language_code() == "de" { s.replace('.', ",") } else { s }
}

#[allow(clippy::too_many_arguments)]
pub fn zeichnen(ui: &mut Ui, w: i32, h: i32, s: &Spiel, p: &Panzer, st: &Stand, platz: Platz, sicht: &game::View, k: f64, e: f64) {
    let (Some(f), Some(j)) = (p.flug.as_ref(), p.jet()) else { return };
    let b = Blick { sicht, k, mitte: [0.5 * w as f64, 0.5 * h as f64], gross: [w as f64, h as f64] };
    let (cx, cy) = (b.mitte[0], b.mitte[1]);
    let innen = platz != Platz::Kommandant;
    let v = s.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
    let ziele: Vec<Ziel> = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
    let mut z = Stift { ui, e };
    let vorn = st.lage.rot.rotate(VORN);
    // ---- the horizon: in the cockpit its ladder, five degrees apart
    let flach = Vec3::new(sicht.forward.x, 0.0, sicht.forward.z).normalize_or_zero();
    let quer = flach.cross(Vec3::Y);
    if innen && !j.boden {
        for i in -17..=17i32 {
            let (sn, cs) = sincos(i as f64 * 5.0 * GRAD);
            let m = (flach * cs + Vec3::new(0.0, sn, 0.0)) * 1000.0;
            if m.dot(sicht.forward) < 880.0 {
                continue;
            }
            let (von, bis) = if i == 0 { (70.0, 300.0) } else { (70.0, 126.0) };
            for q in [-1.0, 1.0] {
                if let (Some(a), Some(c)) = (b.richtung(m + quer * (q * von)), b.richtung(m + quer * (q * bis))) {
                    if b.drin(&a) || b.drin(&c) {
                        z.linie(a, c, if i == 0 { 1.8 } else { 1.2 }, if i == 0 { GRUEN } else { MATT });
                    }
                }
            }
            if i != 0 {
                if let Some(q) = b.richtung(m + quer * 140.0).filter(|q| b.drin(q)) {
                    wort(&mut z, q[0], q[1] + 4.0 * e, &format!("{}", i * 5), 11.0, MATT, false);
                }
            }
        }
    } else if !j.boden {
        // (outside: a short line at each side that says how it lies)
        for q in [-1.0, 1.0] {
            if let (Some(a), Some(c)) = (b.richtung(flach * 1000.0 + quer * (q * 330.0)), b.richtung(flach * 1000.0 + quer * (q * 420.0))) {
                if b.drin(&a) {
                    z.linie(a, c, 1.2, MATT);
                }
            }
        }
    }
    // ---- the mark, the nose, the way it goes
    if let Some(q) = b.richtung(j.ziel).filter(|q| b.drin(q)) {
        ring(&mut z, q, 15.0 * e, 1.6, GRUEN);
        z.kreis(q, 1.6 * e, 0.0, GRUEN);
    }
    if let Some(q) = b.richtung(vorn).filter(|q| b.drin(q) && !j.boden) {
        for (x0, y0, x1, y1) in [(-18.0, 0.0, -6.0, 0.0), (6.0, 0.0, 18.0, 0.0), (0.0, -6.0, 0.0, -14.0)] {
            strich(&mut z, [q[0] + x0 * e, q[1] + y0 * e], [q[0] + x1 * e, q[1] + y1 * e], 1.8, GRUEN);
        }
    }
    if v.length() > 25.0 {
        if let Some(q) = b.richtung(v.normalize_or_zero()).filter(|q| b.drin(q)) {
            ring(&mut z, q, 6.5 * e, 1.5, MATT);
            for (x0, y0, x1, y1) in [(-6.5, 0.0, -17.0, 0.0), (6.5, 0.0, 17.0, 0.0), (0.0, -6.5, 0.0, -13.0)] {
                z.linie([q[0] + x0 * e, q[1] + y0 * e], [q[0] + x1 * e, q[1] + y1 * e], 1.5, MATT);
            }
        }
    }
    if !p.waffen.is_empty() {
        waffe(&mut z, &b, s, p, j, &ziele, v);
    }
    if !j.boden && p.laderaum().is_some() {
        crate::abwurf_hud::marke(&mut z, &|q| b.punkt(q), b.gross, s, p);
    }
    if j.anflug || !j.boden && s.karte.is_some() {
        anflug(&mut z, &b, st.lage.pos, vorn, j, innen);
    }
    // ---- speed and throttle on the left, height and climb on the right
    let seite = 0.27 * h as f64;
    let hoch = f.ueber.max(0.0);
    let knapp = j.bis_boden < 4.0 && !j.boden && j.fahrwerk < 0.5;
    wort(&mut z, cx - seite, cy + 8.0 * e, &format!("{}", (j.tempo * 3.6 + 0.5) as i64), 24.0, if j.grenze && j.tempo < 95.0 && !j.boden { WARM } else { GRUEN }, true);
    wort(&mut z, cx - seite, cy + 24.0 * e, "km/h", 11.0, MATT, true);
    if j.mach > 0.45 {
        wort(&mut z, cx - seite, cy + 42.0 * e, &format!("M {}", komma(j.mach, 2)), 13.0, MATT, true);
    }
    if !j.boden {
        wort(&mut z, cx - seite, cy - 24.0 * e, &format!("{} g", komma(j.last, 1)), 13.0, if j.last > 8.0 { WARM } else { MATT }, true);
    }
    // (above the sea in tens of metres; over what is below while that is near)
    wort(&mut z, cx + seite, cy + 8.0 * e, &format!("{}", rund(st.lage.pos.y, 10.0)), 24.0, if knapp { ROT } else { GRUEN }, true);
    wort(&mut z, cx + seite, cy + 24.0 * e, "m", 11.0, MATT, true);
    if hoch < 1500.0 && !j.boden {
        wort(&mut z, cx + seite, cy + 42.0 * e, &fuell(&t("Boden {} m"), &[format!("{}", if hoch < 30.0 { hoch as i64 } else { rund(hoch, 10.0) })]), 13.0, if knapp { ROT } else { MATT }, true);
    }
    let halb = 46.0 * e;
    let x = cx + seite + 52.0 * e;
    z.linie([x, cy - halb], [x, cy + halb], 1.2, MATT);
    z.linie([x - 4.0 * e, cy], [x + 4.0 * e, cy], 1.2, MATT);
    z.linie([x, cy], [x, cy - clamp(v.y / 120.0, -1.0, 1.0) * halb], 4.0, if knapp { ROT } else { GRUEN });
    schub(&mut z, [cx - seite - 52.0 * e, cy], halb, j);
    // ---- the gear, the brakes
    let mut lampen: Vec<(String, u32)> = Vec::new();
    if j.fahrwerk > 0.0 {
        lampen.push((t("Fahrwerk"), if j.fahrwerk >= 1.0 { GRUEN } else { WARM }));
    }
    if j.klappe > 0.5 && !j.boden {
        lampen.push((t("Luftbremse"), WARM));
    }
    if j.schirm > 0.0 {
        lampen.push((t("Bremsschirm"), GRUEN));
    }
    if j.anflug {
        lampen.push((t("Anflughilfe"), GRUEN));
    }
    crate::pegasus_hud::lampen(p, &mut lampen);
    for (i, (name, farbe)) in lampen.iter().enumerate() {
        wort(&mut z, cx - seite - 52.0 * e, cy + halb + (20.0 + 16.0 * i as f64) * e, name, 12.0, *farbe, true);
    }
    if let Some((x, farbe)) = warnung(s, p, j) {
        wort(&mut z, cx, cy - 0.20 * h as f64, &t(x), 18.0, farbe, true);
    }
    if j.kabine.is_some() {
        crate::pegasus_hud::zeichnen(ui, w, h, s, p, e);
    }
    kompass(ui, w, h, e, sicht);
}

/// the throttle: a bar up to full, above a mark the afterburner
fn schub(z: &mut Stift, m: [f64; 2], halb: f64, j: &Jet) {
    let e = z.e;
    let y = |v: f64| m[1] + halb - v / NACHBRENNER * 2.0 * halb;
    z.linie([m[0], m[1] - halb], [m[0], m[1] + halb], 1.2, MATT);
    z.linie([m[0] - 6.0 * e, y(VOLL)], [m[0] + 6.0 * e, y(VOLL)], 1.4, GRUEN);
    let gas = 0.5 * (j.gas[0] + j.gas[1]);
    let nb = 0.5 * (j.nb[0] + j.nb[1]);
    z.linie([m[0], y(0.0)], [m[0], y(gas * VOLL)], 4.5, GRUEN);
    if nb > 0.02 {
        z.linie([m[0], y(VOLL)], [m[0], y(VOLL + nb * (NACHBRENNER - VOLL))], 4.5, WARM);
    }
    // (the lever itself: where it stands, the engines follow)
    z.linie([m[0] + 4.0 * e, y(j.hebel)], [m[0] + 13.0 * e, y(j.hebel)], 2.2, GRUEN);
    let text = if j.hebel > VOLL { t("Nachbrenner") } else { format!("{} %", (j.hebel * 100.0 + 0.5) as i64) };
    wort(z, m[0], m[1] - halb - 8.0 * e, &text, 12.0, if j.hebel > VOLL { WARM } else { MATT }, true);
}

/// what the weapon chosen needs to be seen
fn waffe(z: &mut Stift, b: &Blick, s: &Spiel, p: &Panzer, j: &Jet, ziele: &[Ziel], v: Vec3) {
    let e = z.e;
    let w = p.waffe();
    if j.boden {
        return;
    }
    if w.rohrwaffe() {
        // ---- the gun: the cross at its bore; for what flies before it, where that has to be met
        let (m, r) = p.bohrung(&s.sim);
        let nah = ziele.iter().enumerate().filter(|(i, q)| *i != p.nr && q.luft && !q.wrack).map(|(_, q)| q).filter(|q| {
            let d = q.wanne_mitte() - m;
            d.length() < 1800.0 && d.dot(r) > 0.90 * d.length()
        });
        if let Some(q) = nah.min_by(|a, c| (a.wanne_mitte() - m).length().total_cmp(&(c.wanne_mitte() - m).length())) {
            let o = q.wanne_mitte();
            let mut treff = o;
            for _ in 0..4 {
                let zeit = (treff - m).length() / (w.v0 + v.dot(r)).max(200.0);
                // (its own speed goes with the shells: what counts is how the other moves against it)
                treff = o + q.tempo * zeit + Vec3::new(0.0, 4.9 * zeit * zeit, 0.0) - (v - r * v.dot(r)) * zeit;
            }
            if let Some(x) = b.punkt(treff).filter(|x| b.drin(x)) {
                let weit = (o - m).length();
                let farbe = if weit < 1000.0 { ROT } else { WARM };
                ring(z, x, 9.0 * e, 2.0, farbe);
                if let Some(q) = b.punkt(o).filter(|q| b.drin(q)) {
                    z.linie(q, x, 1.2, farbe);
                }
                wort(z, x[0], x[1] + 26.0 * e, &format!("{} m", rund(weit, 10.0)), 12.0, farbe, true);
            }
        } else if let Some(h) = game2_core::beschuss::strahl(&s.sim, ziele, Some(p.nr), m, r, 1500.0) {
            // (or where it meets the ground)
            if let Some(x) = b.punkt(h.ort).filter(|x| b.drin(x)) {
                ring(z, x, 9.0 * e, 1.6, WARM);
            }
        }
        return;
    }
    let punkt = |q: Vec3| b.punkt(q);
    ziel_kasten(z, p, ziele, &punkt, &|q| b.drin(q));
    let gefasst = p.fang.and_then(|f| ziele.get(f.0).map(|q| (q, f.1)));
    if let Some((q, zeit)) = gefasst {
        let weit = (q.wanne_mitte() - p.lage(&s.sim).pos).length();
        if let Some(x) = b.punkt(q.wanne_mitte()).filter(|x| b.drin(x)) {
            wort(z, x[0], x[1] - 30.0 * e, &format!("{} km", komma(weit / 1000.0, 1)), 13.0, if zeit >= FANG { ROT } else { WARM }, true);
        }
    }
    if w.gleitet && gefasst.is_none() {
        // ---- a bomb without a target: down to where it would fall
        if let Some((ort, _)) = p.bombe_faellt(&s.sim) {
            if let Some(x) = b.punkt(ort) {
                let von = b.richtung(v.normalize_or_zero()).unwrap_or(b.mitte);
                let y = [x[0], x[1].min(b.gross[1] - 30.0 * e)];
                z.linie(von, y, 1.2, MATT);
                if b.drin(&x) {
                    ring(z, x, 12.0 * e, 1.8, WARM);
                    z.kreis(x, 2.0 * e, 0.0, WARM);
                } else {
                    z.linie([y[0] - 10.0 * e, y[1]], [y[0] + 10.0 * e, y[1]], 2.0, WARM);
                }
            }
        }
    }
}

/// the airfield: where it is; with the help the gates of the glide path and how far beside it one is
fn anflug(z: &mut Stift, b: &Blick, ort: Vec3, vorn: Vec3, j: &Jet, innen: bool) {
    let e = z.e;
    let a = flugplatz::anflug(ort, vorn);
    let [weit, rechts, hoch] = a.ablage(ort);
    let platz = Vec3::new(flugplatz::BAHN_X, flugplatz::PLATZ_Y, 0.5 * (flugplatz::BAHN_Z[0] + flugplatz::BAHN_Z[1]));
    if !j.anflug {
        // (a small flag over the field)
        let km = (platz - ort).length() / 1000.0;
        if km > 1.5 {
            if let Some(q) = b.punkt(platz + Vec3::new(0.0, 60.0, 0.0)).filter(|q| b.drin(q)) {
                for (x, y) in [(-6.0, -8.0), (6.0, -8.0)] {
                    z.linie(q, [q[0] + x * e, q[1] + y * e], 1.4, MATT);
                }
                z.linie([q[0] - 6.0 * e, q[1] - 8.0 * e], [q[0] + 6.0 * e, q[1] - 8.0 * e], 1.4, MATT);
                wort(z, q[0], q[1] - 13.0 * e, &fuell(&t("Flugplatz {} km"), &[komma(km, 1)]), 12.0, MATT, true);
            }
        }
        return;
    }
    // ---- gates every 400 m, 60 m wide far out, as wide as the runway at its end
    let quer = a.hin.cross(Vec3::Y);
    let mut d = 400.0 * ((weit / 400.0) as i64 as f64).min(14.0);
    let nah = d;
    while d >= 400.0 {
        let m = a.gleitweg(d);
        let (br, ho) = (BAHN_B + 16.0 * (d / 5600.0), 9.0 + 14.0 * (d / 5600.0));
        let ecken = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| b.punkt(m + quer * (x * br) + Vec3::new(0.0, y * ho, 0.0)));
        let farbe = if d == nah { GRUEN } else { MATT };
        if let [Some(p0), Some(p1), Some(p2), Some(p3)] = ecken {
            if [p0, p1, p2, p3].iter().any(|q| b.drin(q)) {
                for (x, y) in [(p0, p1), (p1, p2), (p2, p3), (p3, p0)] {
                    z.linie(x, y, if d == nah { 2.0 } else { 1.2 }, farbe);
                }
            }
        }
        d -= 400.0;
    }
    if let Some(q) = b.punkt(a.schwelle + a.hin * flugplatz::AUFSETZEN).filter(|q| b.drin(q) && weit > 250.0) {
        // (the place to touch down)
        for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            z.linie([q[0] + x * 5.0 * e, q[1] + y * 5.0 * e], [q[0] + x * 13.0 * e, q[1] + y * 13.0 * e], 1.8, WARM);
        }
    }
    // ---- beside the line, over the path: two needles under the middle
    let (mx, my, r) = (b.mitte[0], b.mitte[1] + if innen { 0.21 } else { 0.25 } * b.gross[1], 34.0 * e);
    z.kreis([mx, my], r, 1.2, MATT);
    let n = [clamp(-rechts / (0.065 * weit.max(500.0)), -1.0, 1.0), clamp(-hoch / (0.030 * weit.max(500.0)), -1.0, 1.0)];
    let gut = n[0].abs() < 0.3 && n[1].abs() < 0.4;
    let farbe = if gut { GRUEN } else { WARM };
    z.linie([mx + n[0] * r * 0.9, my - r * 0.75], [mx + n[0] * r * 0.9, my + r * 0.75], 2.0, farbe);
    z.linie([mx - r * 0.75, my - n[1] * r * 0.9], [mx + r * 0.75, my - n[1] * r * 0.9], 2.0, farbe);
    wort(z, mx, my + r + 15.0 * e, &fuell(&t("Bahn {}  ·  {} km"), &[String::from(a.nummer), komma(weit.max(0.0) / 1000.0, 1)]), 13.0, farbe, true);
}

/// what he has to know now
fn warnung(s: &Spiel, p: &Panzer, j: &Jet) -> Option<(&'static str, u32)> {
    let ueber = p.flug.as_ref().map_or(0.0, |f| f.ueber);
    let links = |x: bool| p.bau.module.iter().zip(&p.schaden.teile).any(|(m, h)| m.teil == Teil::Motor && (m.lo.x + m.hi.x > 0.0) == x && *h <= 0.0);
    let w = &j.w;
    let sinkt = j.steigt < -2.0;
    if !j.boden && j.bis_boden < 3.6 && sinkt && !(j.fahrwerk > 0.5 && j.steigt > -9.0) {
        return Some(("Hochziehen!", ROT));
    }
    if links(true) && links(false) && !j.boden {
        return Some((if j.kabine.is_some() { "Beide Triebwerke aus! Gleiten und landen." } else { "Beide Triebwerke aus! Gleiten und landen, oder zweimal E." }, ROT));
    }
    if !j.boden && p.teil(|t| t == Teil::Fluegel) <= 0.0 {
        return Some((if j.kabine.is_some() { "Flügel verloren!" } else { "Flügel verloren! Zweimal E: Schleudersitz." }, ROT));
    }
    if j.umkehr {
        return Some(("Rand des Luftraums: Das Flugzeug dreht um.", WARM));
    }
    if !j.boden && j.grenze && j.tempo < w.anflug * 0.92 && ueber > 4.0 {
        return Some(("Zu langsam! Schub geben, Nase senken.", ROT));
    }
    if !j.boden && j.raum.is_some_and(|r| p.lage(&s.sim).pos.y > r.decke - 60.0) {
        return Some(("Höher geht es nicht.", WARM));
    }
    if !j.boden && ueber < 130.0 && j.tempo < 1.2 * w.anflug && sinkt && j.fahrwerk < 0.5 {
        return Some(("Fahrwerk! Taste T.", ROT));
    }
    if links(true) || links(false) {
        return Some(("Ein Triebwerk ausgefallen.", WARM));
    }
    if j.senkrecht > 0.0 {
        return Some(match (j.schweben, j.boden) {
            (true, _) if j.senkrecht < 0.95 => ("Die Düse schwenkt nach unten …", WARM),
            (true, true) => ("Leertaste: senkrecht steigen  ·  V: Düse nach hinten", GRUEN),
            (true, false) => ("Es schwebt  ·  V: weiterfliegen", GRUEN),
            (false, _) => ("Es nimmt Fahrt auf …", WARM),
        });
    }
    if j.boden {
        let f = p.flug.as_ref().map_or(0.0, |f| f.dreht);
        if f < 0.95 {
            return Some(("Die Triebwerke laufen hoch.", WARM));
        }
        if j.tempo > w.abheben && j.hebel > 0.5 && j.ziel.y < 0.035 {
            return Some(("Maus hoch: abheben", GRUEN));
        }
        if j.tempo > 30.0 && j.hebel < 0.2 && j.schirm == 0.0 && j.schirm_da {
            return Some(("V: Bremsschirm  ·  Leertaste: bremsen", GRUEN));
        }
        if j.tempo < 3.0 && j.hebel < 0.05 {
            return Some(("W: Schub  ·  A D oder Maus: lenken  ·  die Startbahn liegt im Westen", GRUEN));
        }
    }
    None
}
