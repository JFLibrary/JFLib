// t_pegasus -- (Munster) game2 --test pegasus, --test kabine: the reconnaissance plane, flown and walked in by the game's own input
//
//   start       its run, the gear in, how fast it gets, how it turns
//   kreisen     the autopilot: chosen on the ground it takes over after the start; it holds a circle, its height, its speed; the keys change
//               them; a race track; the pilot takes the controls back
//   weiter      the crew flies on while the player drives something else, also when the fight begins; he comes back to it in the air
//   landung     down with the help, it stops on the runway's length
//   platz       on the training area: its place on the apron, over the taxiway to the runway, up, circling round the area, down on the runway
//   kabine      the door by T, up the stairs, through the cabin to the rear, each desk sat at, up again, out; shut in while the door is shut
//   sitze       F1, the desks one after the other, F3; the views; no ejection seat

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;

use game2_core::bauart::Art;
use game2_core::flugplatz::{self, BAHN_X, BAHN_Z, PLATZ_Y};
use game2_core::munster::Gelaende;
use game2_core::panzer::{Panzer, Platz};
use game2_core::pegasus::{Form, STAND_Z};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::math::{atan2, sqrt};
use physics::Vec3;

use crate::t_jet::{am_platz, anlauf, ebene, haltung, j, mit, oben, rollen_nach, v, zeigen, NICHTS};
use crate::t_panzer::{lage, lauf, p, GRAD};
use crate::Ctx;

const ART: Art = Art::Pegasus;

pub fn run(c: &mut Ctx) {
    let mut alle = || -> Result<(), String> {
        start(c)?;
        kreisen(c)?;
        weiter(c)?;
        landung(c)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

/// game2 --test kabine: walked in, sat in, and on the training area from its stand round and back
pub fn run_kabine(c: &mut Ctx) {
    let mut alle = || -> Result<(), String> {
        kabine(c)?;
        sitze(c)?;
        let g = crate::app::munster_gelaende();
        platz(c, &g)?;
        wrack(c, &g)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

fn start(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene(ART)?;
    let (weg, tempo, zeit) = anlauf(&mut s, false);
    c.check(weg > 250.0 && weg < 1100.0 && tempo > 55.0 && tempo < 85.0, || format!("Start nach {weg:.0} m mit {tempo:.0} m/s"));
    lauf(&mut s, 60 * 10, &NICHTS);
    let l = lage(&s);
    c.check(l.pos.y > 60.0 && j(&s).fahrwerk < 0.01 && j(&s).nb == [0.0; 2] && p(&s).schaden.struktur > 0.999, || format!("10 s nach dem Abheben {:.0} m hoch, Fahrwerk {:.2}", l.pos.y, j(&s).fahrwerk));
    // as fast as it gets, how it turns
    let mut s = oben(ART, 900.0, 150.0, 1.0)?;
    lauf(&mut s, 60 * 60, &NICHTS);
    let schnell = v(&s).length();
    c.check(schnell > 190.0 && schnell < 270.0, || format!("höchstens {schnell:.0} m/s"));
    let mut s = oben(ART, 900.0, 110.0, 0.5)?;
    zeigen(&mut s, 90.0, 0.0);
    let (mut k, mut g, mut schief) = (0, 0.0f64, 0.0f64);
    while v(&s).normalize_or_zero().x < 0.995 && k < 60 * 60 {
        s.tick(&NICHTS);
        (g, schief) = (g.max(j(&s).last), schief.max(haltung(&lage(&s))[2].abs()));
        k += 1;
    }
    let kurve = k as f64 * DT;
    c.check(kurve < 22.0 && g < 2.7, || format!("90 Grad in {kurve:.1} s mit {g:.1} g"));
    c.check(!p(&s).bau.w.waffen.iter().any(|_| true), || String::from("der Pegasus ist bewaffnet"));
    c.note(&format!("Start nach {weg:.0} m in {zeit:.0} s mit {tempo:.0} m/s, höchstens {schnell:.0} m/s, 90 Grad in {kurve:.1} s mit {g:.1} g, {schief:.0} Grad Schräglage"));
    Ok(())
}

/// how far it is from its line, its height, its speed while it flies `t` seconds: the largest differences; its largest bank
pub fn halten(s: &mut Spiel, t: u32) -> [f64; 4] {
    let reise = p(s).raum().reise;
    let mut m = [0.0f64; 4];
    for _ in 0..60 * t {
        s.tick(&NICHTS);
        let (o, b) = (lage(s).pos, p(s).pegasus().map(|k| k.1.bahn).unwrap_or_default());
        m = [m[0].max(b.ort(o.x, o.z).0.abs()), m[1].max((o.y - b.hoehe).abs()), m[2].max((v(s).length() - reise).abs()), m[3].max(haltung(&lage(s))[2].abs())];
    }
    m
}

pub fn bahn(s: &mut Spiel, f: impl FnOnce(&mut game2_core::pegasus::Bahn)) {
    let n = s.gefecht.as_ref().map_or(0, |g| g.mein);
    if let Some(k) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(n)).and_then(|p| p.kabine_mut()) {
        f(&mut k.bahn);
    }
}

fn kreisen(c: &mut Ctx) -> Result<(), String> {
    // ---- chosen before the start
    let mut s = ebene(ART)?;
    let o = lage(&s).pos;
    bahn(&mut s, |b| b.mitte = [o.x, -2500.0]);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    c.check(p(&s).pegasus().is_some_and(|k| k.1.bahn.an) && !p(&s).kreist(), || String::from("der Autopilot lässt sich am Boden nicht vorwählen"));
    let (weg, _, _) = anlauf(&mut s, false);
    c.check(weg > 0.0, || String::from("mit vorgewähltem Autopiloten hebt es nicht ab"));
    let mut k = 0;
    while !j(&s).selbst && k < 60 * 30 {
        s.tick(&NICHTS);
        k += 1;
    }
    c.check(j(&s).selbst && k < 60 * 20, || format!("der Autopilot übernimmt nach {:.1} s", k as f64 * DT));
    lauf(&mut s, 60 * 100, &NICHTS);
    let m = halten(&mut s, 140);
    c.check(m[0] < 60.0 && m[1] < 25.0 && m[2] < 6.0 && m[3] < 42.0, || format!("Kreis: {:.0} m daneben, {:.0} m Höhe, {:.1} m/s, {:.0} Grad schräg", m[0], m[1], m[2], m[3]));
    // ---- the keys: higher, wider; the mouse only looks round
    let vorher = p(&s).pegasus().map(|k| k.1.bahn).unwrap_or_default();
    lauf(&mut s, 60 * 2, &Eingabe { vor: 1.0, seite: 1.0, blick_x: 0.01, ..NICHTS });
    let b = p(&s).pegasus().map(|k| k.1.bahn).unwrap_or_default();
    c.check(b.hoehe > vorher.hoehe + 250.0 && b.radius > vorher.radius + 400.0 && j(&s).selbst, || format!("W und D: Höhe {:.0} -> {:.0}, Radius {:.0} -> {:.0}", vorher.hoehe, b.hoehe, vorher.radius, b.radius));
    lauf(&mut s, 60 * 90, &NICHTS);
    let m2 = halten(&mut s, 60);
    c.check(m2[0] < 80.0 && m2[1] < 30.0, || format!("weiterer Kreis: {:.0} m daneben, {:.0} m Höhe", m2[0], m2[1]));
    // ---- the race track, at a desk by V
    s.tick(&Eingabe { platz: Some(1), ..NICHTS });
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    c.check(p(&s).pegasus().is_some_and(|k| k.1.bahn.form == Form::Rennbahn && k.1.bahn.an), || String::from("V am Pult: keine Rennbahn"));
    bahn(&mut s, |b| (b.radius, b.hoehe) = (1500.0, 900.0));
    lauf(&mut s, 60 * 150, &NICHTS);
    let m3 = halten(&mut s, 180);
    c.check(m3[0] < 160.0 && m3[1] < 30.0 && m3[3] < 45.0, || format!("Rennbahn: {:.0} m daneben, {:.0} m Höhe, {:.0} Grad schräg", m3[0], m3[1], m3[3]));
    // ---- the pilot flies again
    s.tick(&Eingabe { platz: Some(0), ..NICHTS });
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    zeigen(&mut s, 45.0, 0.0);
    lauf(&mut s, 60 * 40, &NICHTS);
    let h = haltung(&lage(&s));
    c.check(!j(&s).selbst && (h[0] - 45.0).abs() < 4.0, || format!("nach dem Ausschalten fliegt es nach {:.0} Grad", h[0]));
    c.note(&format!("Autopilot: Kreis {:.0} m, {:.0} m Höhe, {:.1} m/s, {:.0} Grad schräg; Rennbahn {:.0} m daneben", m[0], m[1], m[2], m[3], m3[0]));
    Ok(())
}

fn weiter(c: &mut Ctx) -> Result<(), String> {
    let mut s = oben(ART, 700.0, 100.0, 0.5)?;
    let o = lage(&s).pos;
    let q = (Vec3::new(o.x, 0.0, 200.0), 0.0);
    s.panzer_dazu(Art::Leopard, q, q);
    bahn(&mut s, |b| b.mitte = [o.x, 6000.0]);
    // into the Leopard, the plane stays up
    s.tick(&Eingabe { wechsel: 1, ..NICHTS });
    c.check(p(&s).bau.art == Art::Leopard, || String::from("aus dem kreisenden Pegasus kommt man nicht in ein anderes Fahrzeug"));
    let stand = |s: &Spiel| s.gefecht.as_ref().map(|g| (g.panzer[0].lage(&s.sim).pos, g.panzer[0].kreist(), g.panzer[0].zerstoert())).unwrap_or((Vec3::ZERO, false, true));
    lauf(&mut s, 60 * 120, &NICHTS);
    let (o1, kreist, tot) = stand(&s);
    c.check(kreist && !tot && o1.y > 600.0, || format!("allein fliegt es nicht weiter: {:.0} m hoch, zerstört: {tot}", o1.y));
    // the fight begins: it flies on where it is
    s.tick(&Eingabe { gefecht: true, ..NICHTS });
    lauf(&mut s, 30, &NICHTS);
    let (o2, kreist, _) = stand(&s);
    c.check(kreist && (o2 - o1).length() < 80.0, || format!("der Beginn des Gefechts versetzt es um {:.0} m", (o2 - o1).length()));
    s.tick(&Eingabe { zuruecksetzen: true, ..NICHTS });
    c.check(!stand(&s).1, || String::from("R stellt es nicht zurück"));
    // back into it in the air
    let mut s = oben(ART, 700.0, 100.0, 0.5)?;
    s.panzer_dazu(Art::Leopard, q, q);
    s.tick(&Eingabe { wechsel: 1, ..NICHTS });
    lauf(&mut s, 600, &NICHTS);
    s.tick(&Eingabe { wechsel: 1, ..NICHTS });
    c.check(p(&s).bau.art == ART && j(&s).selbst && s.modus == Modus::ImPanzer, || String::from("man kommt nicht zurück in den kreisenden Pegasus"));
    // no ejection seat: E says to land first
    for _ in 0..4 {
        s.tick(&Eingabe { benutzen: true, ..NICHTS });
        lauf(&mut s, 10, &NICHTS);
    }
    c.check(s.modus == Modus::ImPanzer && s.schirm.is_none(), || String::from("aus dem Pegasus wird man hinausgeschleudert"));
    Ok(())
}

/// down along the glide path to z0 (the way it flies: north) with the help, then braked -> where it touched, the sink rate, the roll
pub fn hinunter(s: &mut Spiel, x: f64, z0: f64, y0: f64) -> (Vec3, f64, f64) {
    let (mut k, mut sinkt) = (0, 0.0);
    while !j(s).boden && !p(s).zerstoert() && k < 60 * 200 {
        let o = lage(s).pos;
        let vor = 450.0;
        let hoch = (o.z - z0 - vor) * 0.0524 + y0 - o.y;
        zeigen(s, (atan2((x - o.x) * 1.6, 900.0) / GRAD).clamp(-35.0, 35.0), atan2(hoch, vor) / GRAD);
        sinkt = v(s).y;
        s.tick(&NICHTS);
        k += 1;
    }
    let o = lage(s).pos;
    for _ in 0..60 * 60 {
        let q = lage(s).pos;
        zeigen(s, ((x - q.x) * 0.3).clamp(-4.0, 4.0), 0.0);
        s.tick(&Eingabe { bremse: true, vor: -1.0, ..NICHTS });
        if v(s).length() < 0.3 {
            break;
        }
    }
    (o, -sinkt, (lage(s).pos - o).length())
}

/// blown up on its stand: the tail torn off comes to rest on the ground, not in it (WRACK_HECK: where the burnt wreck's model has it)
fn wrack(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(g)?;
    let n = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == ART)).ok_or("kein Pegasus auf dem Platz")?;
    if let Some(g) = s.gefecht.as_mut() {
        g.beenden(&mut s.sim, n, game2_core::panzer::Ende::Ausgebrannt, true);
    }
    lauf(&mut s, 60 * 30, &NICHTS);
    let heck = peg(&s, n).stand(&s.sim).turm_ab.ok_or("sein Heck reißt nicht ab")?;
    // (the root of the fin, the lowest of the tail in the wreck's model)
    let fuss = heck.transform_point(Vec3::new(0.0, 2.48, -9.0));
    let ueber = fuss.y - g.hoehe(fuss.x, fuss.z);
    let steht = heck.rot.rotate(Vec3::Y).y;
    c.check(ueber.abs() < 0.35 && steht > 0.95, || format!("das abgerissene Heck liegt {ueber:.2} m über dem Boden, geneigt um {steht:.2}"));
    c.note(&format!("das abgerissene Heck: {ueber:.2} m über dem Boden, {steht:.3}"));
    Ok(())
}

fn landung(c: &mut Ctx) -> Result<(), String> {
    let mut s = oben(ART, 260.0, 95.0, 0.4)?;
    let o = lage(&s).pos;
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    let (_, sinkt, rollt) = hinunter(&mut s, o.x, o.z - 4600.0, 0.0);
    c.check(j(&s).boden && p(&s).schaden.struktur > 0.99 && sinkt < 3.0, || format!("die Landung misslingt: {:.0} %, {sinkt:.1} m/s", 100.0 * p(&s).schaden.struktur));
    c.check(rollt < 1100.0 && v(&s).length() < 0.5, || format!("es rollt {rollt:.0} m aus"));
    c.note(&format!("Landung mit Hilfe: sinkt {sinkt:.1} m/s, rollt {rollt:.0} m"));
    Ok(())
}

/// vehicle n, also while nobody sits in it
pub fn peg(s: &Spiel, n: usize) -> &Panzer {
    s.gefecht.as_ref().map_or_else(|| p(s), |g| &g.panzer[n])
}

/// the figure in the aircraft's frame
pub fn fuss(s: &Spiel, n: usize) -> Vec3 {
    s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[n].lage(&s.sim).inverse_transform_point(s.figur.position))
}

/// on foot towards a place of the aircraft's frame (x to the left, z ahead) -> where he is then
pub fn gehe(s: &mut Spiel, n: usize, x: f64, z: f64, sekunden: u32) -> Vec3 {
    for _ in 0..60 * sekunden {
        let a = fuss(s, n);
        let d = Vec3::new(x - a.x, 0.0, z - a.z);
        if sqrt(d.x * d.x + d.z * d.z) < 0.08 {
            break;
        }
        let w = s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[n].lage(&s.sim).rot.rotate(d));
        s.kamera.yaw = atan2(-w.x, -w.z);
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
    }
    lauf(s, 12, &NICHTS);
    fuss(s, n)
}

fn kabine(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene(ART)?;
    c.check(s.panzer_aussteigen() && s.modus == Modus::ZuFuss, || String::from("man kommt nicht heraus"));
    // beside its nose on the left; the door shut: no way in
    let hin = |s: &mut Spiel, a: Vec3| {
        s.figur = physics::CharacterState::new(s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[0].lage(&s.sim).transform_point(a)));
        s.kamera_setzen();
    };
    hin(&mut s, Vec3::new(5.2, 0.1, 10.1));
    lauf(&mut s, 60, &NICHTS);
    let a = gehe(&mut s, 0, 0.0, 10.1, 6);
    c.check(a.y < 0.3 && a.x > 1.2, || format!("durch die geschlossene Tür: {a:?}"));
    hin(&mut s, Vec3::new(5.0, 0.1, 10.1));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 6, &NICHTS);
    c.check(peg(&s, 0).treppe() > 0.99, || format!("T klappt die Treppe nicht aus: {:.2}", peg(&s, 0).treppe()));
    let oben = gehe(&mut s, 0, 0.0, 10.1, 9);
    c.check((oben.y - 1.8).abs() < 0.08 && oben.x.abs() < 0.3, || format!("über die Treppe hinein: {oben:?}"));
    // (in the narrow cabin the camera is the eye)
    c.check(s.in_einer_kabine() && s.kamera_nah && s.kamera_abstand == 0.0, || format!("in der Kabine steht die Kamera {:.2} m hinter der Figur", s.kamera_abstand));
    // through to the rear: beside the desks on the left, then on the right, past the leader
    let weg = [(0.0, 9.0), (0.36, 7.9), (0.36, 5.4), (-0.36, 4.7), (-0.36, 1.7), (-0.26, 0.6), (-0.10, -0.6), (-0.05, -1.6), (-0.04, -3.2)];
    for (x, z) in weg {
        let letzter = gehe(&mut s, 0, x, z, 8);
        c.check((letzter.x - x).abs() < 0.16 && (letzter.z - z).abs() < 0.16 && (letzter.y - 1.8).abs() < 0.08, || format!("durch die Kabine nach {x:.2}, {z:.2}: {letzter:?}"));
    }
    // each seat from the aisle: the nearest one, up again into the aisle
    let n = peg(&s, 0).pegasus().map_or(0, |k| k.0.pulte.len());
    for sitz in 0..=n {
        let ort = if sitz == 0 { Vec3::new(0.0, 1.82, 11.2) } else { peg(&s, 0).pegasus().map(|k| k.0.pulte[sitz - 1].ort).map_or(Vec3::ZERO, |o| Vec3::new(if sitz == n { -0.3 } else { -0.36 * o.x.signum() }, 1.82, o.z)) };
        hin(&mut s, ort);
        lauf(&mut s, 20, &NICHTS);
        s.benutzen("panzer:0");
        lauf(&mut s, 5, &NICHTS);
        let am = if sitz == 0 { peg(&s, 0).platz == Platz::Fahrer } else { peg(&s, 0).am_pult() == Some(sitz - 1) };
        c.check(am, || format!("Sitz {sitz}: {:?} {:?}", peg(&s, 0).platz, peg(&s, 0).am_pult()));
        c.check(s.panzer_aussteigen(), || format!("von Sitz {sitz} kommt man nicht hoch"));
        lauf(&mut s, 20, &NICHTS);
        let a = fuss(&s, 0);
        c.check((a - ort).length() < 0.35, || format!("von Sitz {sitz} steht man bei {a:?} statt {ort:?}"));
    }
    // out again; the door shut behind him keeps him in
    let zurueck = [(0.0, 11.0), (0.0, 10.1), (2.0, 10.1), (4.6, 10.1)];
    let mut a = Vec3::ZERO;
    for (x, z) in zurueck {
        a = gehe(&mut s, 0, x, z, 6);
    }
    c.check(a.y.abs() < 0.12 && a.x > 4.3, || format!("die Treppe hinunter: {a:?}"));
    lauf(&mut s, 60, &NICHTS);
    c.check(!s.in_einer_kabine() && !s.kamera_nah && s.kamera_abstand > 1.0, || format!("draußen steht die Kamera {:.2} m hinter der Figur", s.kamera_abstand));
    hin(&mut s, Vec3::new(0.0, 1.82, 10.1));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 6, &NICHTS);
    let a = gehe(&mut s, 0, 3.0, 10.1, 5);
    c.check(peg(&s, 0).treppe() < 0.01 && a.x < 1.0 && a.y > 1.6, || format!("durch die geschlossene Tür hinaus: {a:?}"));
    // it rolls: the walls go with it, the door is shut
    s.benutzen("panzer:0");
    s.tick(&Eingabe { platz: Some(0), auf: true, ..NICHTS });
    lauf(&mut s, 60 * 5, &NICHTS);
    for _ in 0..60 * 20 {
        s.tick(&Eingabe { vor: if j(&s).hebel < 0.6 { 1.0 } else { 0.0 }, ..NICHTS });
    }
    c.check(!peg(&s, 0).offen && v(&s).length() > 12.0, || format!("mit offener Tür rollt es: {:.1} m/s", v(&s).length()));
    Ok(())
}

fn sitze(c: &mut Ctx) -> Result<(), String> {
    let mut s = oben(ART, 800.0, 95.0, 0.5)?;
    let mut folge = alloc::vec::Vec::new();
    for _ in 0..6 {
        s.tick(&Eingabe { platz: Some(1), ..NICHTS });
        lauf(&mut s, 10, &NICHTS);
        folge.push(p(&s).am_pult().unwrap_or(99));
    }
    c.check(folge == [0, 1, 2, 3, 4, 0], || format!("F2 geht die Pulte so durch: {folge:?}"));
    c.check(j(&s).selbst, || String::from("ohne Pilot am Steuer übernimmt der Copilot nicht"));
    // the eye at the desk looks at its screen and turns with the head; the wheel leans to it
    let blick = |s: &Spiel| p(s).ansicht(&s.sim).map(|v| (lage(s).inverse_transform_point(v.eye), lage(s).rot.inverse_rotate(v.forward)));
    let (auge, vorn) = blick(&s).ok_or("keine Ansicht am Pult")?;
    c.check((auge - Vec3::new(-0.36, 3.04, 7.3)).length() < 0.1 && vorn.x < -0.9, || format!("am ersten Pult: Auge {auge:?}, Blick {vorn:?}"));
    lauf(&mut s, 30, &Eingabe { blick_x: 0.02, ..NICHTS });
    let (_, dann) = blick(&s).ok_or("keine Ansicht am Pult")?;
    c.check(dann.dot(vorn) < 0.9, || String::from("am Pult dreht sich der Kopf nicht"));
    let feld = p(&s).blickfeld(0.9);
    s.tick(&Eingabe { zoom: 1.0, ..NICHTS });
    lauf(&mut s, 60, &NICHTS);
    c.check(p(&s).blickfeld(0.9) < feld - 0.1, || String::from("das Mausrad beugt nicht zum Schirm"));
    s.tick(&Eingabe { platz: Some(2), ..NICHTS });
    c.check(p(&s).platz == Platz::Kommandant && blick(&s).is_some_and(|b| b.0.length() > 20.0), || String::from("F3 zeigt es nicht von außen"));
    s.tick(&Eingabe { platz: Some(0), ..NICHTS });
    c.check(p(&s).platz == Platz::Fahrer && blick(&s).is_some_and(|b| (b.0 - Vec3::new(0.5, 3.1, 12.18)).length() < 0.05), || String::from("F1 ist nicht der Platz des Piloten"));
    Ok(())
}

fn platz(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = am_platz(ART, g)?;
    let l = lage(&s).pos;
    c.check((l - Vec3::new(flugplatz::STAND[0], PLATZ_Y, STAND_Z)).length() < 0.6, || format!("es steht bei {l:?}"));
    lauf(&mut s, 60 * 6, &NICHTS);
    let mut da = true;
    for (x, z, tempo, nah) in [(-1014.0, 372.0, 5.0, 8.0), (-1030.0, 410.0, 6.0, 9.0), (-1030.0, 735.0, 14.0, 12.0), (-1046.0, 786.0, 5.0, 9.0), (-1102.0, 785.0, 6.0, 9.0), (BAHN_X, 730.0, 5.0, 9.0)] {
        da &= rollen_nach(&mut s, x, z, tempo, nah);
    }
    rollen_nach(&mut s, BAHN_X, 620.0, 7.0, 8.0);
    let l = lage(&s).pos;
    c.check(da && p(&s).schaden.struktur > 0.999 && (l.x - BAHN_X).abs() < 12.0, || format!("es rollt nicht zur Startbahn, es steht bei {:.0}, {:.0}", l.x, l.z));
    // ---- up with the autopilot chosen: round the area without anybody's hand
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    let z0 = lage(&s).pos.z;
    while !p(&s).zerstoert() && j(&s).boden && lage(&s).pos.z > BAHN_Z[0] {
        let o = lage(&s).pos;
        let hoch = if v(&s).length() > 60.0 { 8.0 } else { 0.0 };
        zeigen(&mut s, ((BAHN_X - o.x) * 0.15).clamp(-4.0, 4.0), hoch);
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
    }
    let weg = z0 - lage(&s).pos.z;
    lauf(&mut s, 60 * 90, &NICHTS);
    let m = halten(&mut s, 130);
    c.check(!p(&s).zerstoert() && j(&s).selbst && m[0] < 60.0 && m[1] < 25.0, || format!("um den Platz: {:.0} m neben dem Kreis, {:.0} m neben der Höhe", m[0], m[1]));
    // ---- round to the south and down on the runway
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    for (x, z, y) in [(-4200.0, 1500.0, 560.0), (-3200.0, 5600.0, 420.0), (BAHN_X, 6200.0, 320.0)] {
        for _ in 0..60 * 120 {
            let o = lage(&s).pos;
            let d = Vec3::new(x - o.x, 0.0, z - o.z);
            if d.length() < 600.0 {
                break;
            }
            zeigen(&mut s, atan2(d.x, -d.z) / GRAD, (atan2(y - o.y, 900.0) / GRAD).clamp(-8.0, 10.0));
            let t = v(&s).length();
            s.tick(&Eingabe { vor: if t < 95.0 { 1.0 } else if t > 105.0 { -1.0 } else { 0.0 }, ..NICHTS });
        }
    }
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    let (o, sinkt, rollt) = hinunter(&mut s, BAHN_X, BAHN_Z[1] - flugplatz::AUFSETZEN, PLATZ_Y);
    c.check(j(&s).boden && (o.x - BAHN_X).abs() < 12.0 && o.z < BAHN_Z[1] && o.z > 0.0, || format!("es setzt bei {:.0}, {:.0} auf", o.x, o.z));
    c.check(p(&s).schaden.struktur > 0.99 && v(&s).length() < 0.4 && lage(&s).pos.z > BAHN_Z[0], || format!("es kommt auf der Bahn nicht zum Stehen ({rollt:.0} m)"));
    mit(&mut s, |j| j.hebel = 0.0);
    // ---- the door down, out over the stairs
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 6, &NICHTS);
    s.tick(&Eingabe { platz: Some(1), ..NICHTS });
    let auf = s.panzer_aussteigen();
    let n = s.gefecht.as_ref().map_or(0, |g| g.mein);
    let mut a = Vec3::ZERO;
    for (x, z) in [(0.36, 7.9), (0.0, 9.0), (0.0, 10.1), (4.8, 10.1)] {
        a = gehe(&mut s, n, x, z, 9);
    }
    c.check(auf && a.x > 4.3 && a.y < 0.3, || format!("nach der Landung hinaus: {a:?}"));
    c.note(&format!("auf dem Platz: Start nach {weg:.0} m, Kreis {:.0} m daneben, Landung bei z = {:.0} mit {sinkt:.1} m/s Sinken, steht nach {rollt:.0} m", m[0], o.z));
    Ok(())
}
