// t_awacs -- (Munster) game2 --test awacs, --test luftlage: the flying radar E-3A, flown and walked in by the game's own input, and what it sees
//
// awacs
//   start       its run, how fast it gets, how it turns, the dome that goes round
//   bahn        the autopilot on the race track it has from the start, a circle, the keys
//   landung     down with the help
//   kabine      the door by T, up the steps, the aisle to the bunks, each seat reached from it, up again, out; shut in while the door is shut
//   sitze       F2 through the ten desks; the eye at them
//   platz       from the flight line to the runway, up, round the area, down on the runway, out
//   wrack       blown up on its stand: the tail torn off lies on the ground
// luftlage
//   fliegt      a silent helicopter is on the radar after two turns: where, how high, how fast; low and slow behind a hill it often is not; far off
//               and on one's own side never; it moves on between two turns, and is forgotten when it landed
//   radar       without its aerial it only listens; the desk's key T
//   uebung      the whole area: the helicopters fly while it looks and land when it is gone; what it finds, the same numbers on every system
//   zusammen    with the Pegasus in the air too the finds are surer than with either alone; both on the red side
//   gefecht     a fight with it in the air, the crews on the ground know of the aircraft
//   schirme     its screens: the air on its own picture; none betrays what is not found

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::aufklaerung::{Band, Fund, Kenntnis, Klasse, ART_AB, KLASSE_AB};
use game2_core::awacs::{STAND_Z, VERLOREN};
use game2_core::bauart::Art;
use game2_core::flugplatz::{self, BAHN_X, BAHN_Z, PLATZ_Y};
use game2_core::munster::Gelaende;
use game2_core::panzer::Platz;
use game2_core::pegasus::Form;
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::math::{atan2, sincos, sqrt};
use physics::{Iso, Quat, Vec3};

use crate::t_aufklaerung::{a, daneben, fuehren_nr, spiel_mit, summe, wo};
use crate::t_jet::{am_platz, anlauf, ebene, haltung, j, mit, oben, rollen_nach, v, zeigen, NICHTS};
use crate::t_panzer::{lage, lauf, p, GRAD};
use crate::t_pegasus::{bahn, fuss, gehe, halten, hinunter, peg};
use crate::Ctx;

const ART: Art = Art::E3A;
/// its floor
const BODEN: f64 = 3.2;

type Teil = (&'static str, fn(&mut Ctx, &Arc<Gelaende>) -> Result<(), String>);

/// (`--teil NAME`: only that one)
fn alle(c: &mut Ctx, teile: &[Teil]) {
    let g = crate::app::munster_gelaende();
    let nur = crate::arg("--teil");
    for (_, f) in teile.iter().filter(|t| nur.as_ref().is_none_or(|n| n == t.0)) {
        if let Err(e) = f(c, &g) {
            c.check(false, || e);
        }
    }
}

pub fn run(c: &mut Ctx) {
    alle(c, &[("start", start), ("autopilot", autopilot), ("landung", landung), ("kabine", kabine), ("sitze", sitze), ("platz", platz), ("wrack", wrack)]);
}

/// game2 --test luftlage
pub fn run_luftlage(c: &mut Ctx) {
    alle(c, &[("fliegt", fliegt), ("radar", radar), ("uebung", uebung), ("zusammen", zusammen), ("gefecht", gefecht), ("schirme", schirme)]);
}

fn start(c: &mut Ctx, _: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = ebene(ART)?;
    let (weg, tempo, zeit) = anlauf(&mut s, false);
    c.check(weg > 500.0 && weg < 1350.0 && tempo > 60.0 && tempo < 95.0, || format!("Start nach {weg:.0} m mit {tempo:.0} m/s"));
    lauf(&mut s, 60 * 15, &NICHTS);
    let l = lage(&s);
    c.check(l.pos.y > 60.0 && j(&s).fahrwerk < 0.01 && j(&s).nb == [0.0; 2] && p(&s).schaden.struktur > 0.999, || format!("15 s nach dem Abheben {:.0} m hoch, Fahrwerk {:.2}", l.pos.y, j(&s).fahrwerk));
    let mut s = oben(ART, 1500.0, 170.0, 1.0)?;
    lauf(&mut s, 60 * 60, &NICHTS);
    let schnell = v(&s).length();
    c.check(schnell > 200.0 && schnell < 280.0, || format!("höchstens {schnell:.0} m/s"));
    let mut s = oben(ART, 1500.0, 130.0, 0.6)?;
    zeigen(&mut s, 90.0, 0.0);
    let (mut k, mut g, mut schief) = (0, 0.0f64, 0.0f64);
    while v(&s).normalize_or_zero().x < 0.995 && k < 60 * 60 {
        s.tick(&NICHTS);
        (g, schief) = (g.max(j(&s).last), schief.max(haltung(&lage(&s))[2].abs()));
        k += 1;
    }
    let kurve = k as f64 * DT;
    c.check(kurve > 10.0 && kurve < 34.0 && g < 2.4, || format!("90 Grad in {kurve:.1} s mit {g:.1} g"));
    c.check(p(&s).bau.w.waffen.is_empty(), || String::from("die E-3A ist bewaffnet"));
    // ---- its dome goes round, once in ten seconds
    let kuppel = |s: &Spiel| p(s).bau.gelenke.iter().position(|g| g.name == "kuppel").map(|i| p(s).gelenke[i]);
    let vorher = kuppel(&s).ok_or("sie hat keine Kuppel")?;
    let mut dreht = 0.0;
    let mut letzte = vorher;
    for _ in 0..60 * 10 {
        s.tick(&NICHTS);
        let da = kuppel(&s).unwrap_or(0.0);
        dreht += game::camera::wrap_angle(da - letzte).abs();
        letzte = da;
    }
    c.check((dreht - core::f64::consts::TAU).abs() < 0.4, || format!("die Kuppel dreht sich in 10 s um {:.0} Grad", dreht / GRAD));
    c.note(&format!("Start nach {weg:.0} m in {zeit:.0} s mit {tempo:.0} m/s, höchstens {schnell:.0} m/s, 90 Grad in {kurve:.1} s mit {g:.1} g, {schief:.0} Grad Schräglage"));
    Ok(())
}

fn autopilot(c: &mut Ctx, _: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = oben(ART, 1500.0, 120.0, 0.5)?;
    let o = lage(&s).pos;
    let erste = p(&s).pegasus().map(|k| k.1.bahn).ok_or("sie hat keine Kabine")?;
    c.check(erste.form == Form::Rennbahn && erste.radius > 2000.0 && erste.hoehe > 1500.0, || format!("ihre erste Bahn: {erste:?}"));
    bahn(&mut s, |b| b.mitte = [o.x, o.z - 3000.0]);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    c.check(j(&s).selbst, || String::from("der Autopilot übernimmt nicht"));
    lauf(&mut s, 60 * 150, &NICHTS);
    let m = halten(&mut s, 200);
    c.check(m[0] < 200.0 && m[1] < 30.0 && m[2] < 7.0 && m[3] < 42.0, || format!("Rennbahn: {:.0} m daneben, {:.0} m Höhe, {:.1} m/s, {:.0} Grad schräg", m[0], m[1], m[2], m[3]));
    // ---- higher, wider; a circle from a desk
    let vorher = p(&s).pegasus().map(|k| k.1.bahn).unwrap_or_default();
    lauf(&mut s, 60 * 2, &Eingabe { vor: 1.0, seite: 1.0, ..NICHTS });
    let b = p(&s).pegasus().map(|k| k.1.bahn).unwrap_or_default();
    c.check(b.hoehe > vorher.hoehe + 250.0 && b.radius > vorher.radius + 400.0, || format!("W und D: Höhe {:.0} -> {:.0}, Radius {:.0} -> {:.0}", vorher.hoehe, b.hoehe, vorher.radius, b.radius));
    s.tick(&Eingabe { platz: Some(1), ..NICHTS });
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    c.check(p(&s).pegasus().is_some_and(|k| k.1.bahn.form == Form::Kreis && k.1.bahn.an), || String::from("V am Pult: kein Kreis"));
    lauf(&mut s, 60 * 120, &NICHTS);
    let k = halten(&mut s, 120);
    c.check(k[0] < 80.0 && k[1] < 30.0 && k[3] < 42.0, || format!("Kreis: {:.0} m daneben, {:.0} m Höhe, {:.0} Grad schräg", k[0], k[1], k[3]));
    c.note(&format!("Autopilot: Rennbahn {:.0} m daneben, {:.0} m Höhe, {:.1} m/s, {:.0} Grad schräg; Kreis {:.0} m daneben", m[0], m[1], m[2], m[3], k[0]));
    Ok(())
}

fn landung(c: &mut Ctx, _: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = oben(ART, 280.0, 100.0, 0.4)?;
    let o = lage(&s).pos;
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    let (_, sinkt, rollt) = hinunter(&mut s, o.x, o.z - 5000.0, 0.0);
    c.check(j(&s).boden && p(&s).schaden.struktur > 0.99 && sinkt < 3.2, || format!("die Landung misslingt: {:.0} %, {sinkt:.1} m/s", 100.0 * p(&s).schaden.struktur));
    c.check(rollt < 1350.0 && v(&s).length() < 0.5, || format!("sie rollt {rollt:.0} m aus"));
    c.note(&format!("Landung mit Hilfe: sinkt {sinkt:.1} m/s, rollt {rollt:.0} m"));
    Ok(())
}

fn kabine(c: &mut Ctx, _: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = ebene(ART)?;
    c.check(s.panzer_aussteigen() && s.modus == Modus::ZuFuss, || String::from("man kommt nicht heraus"));
    let tuer = p_raum(&s).tuer[1];
    let hin = |s: &mut Spiel, a: Vec3| {
        s.figur = physics::CharacterState::new(s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[0].lage(&s.sim).transform_point(a)));
        s.kamera_setzen();
    };
    // ---- shut: no way in; T lets the stairs down
    hin(&mut s, Vec3::new(5.6, 0.1, tuer));
    lauf(&mut s, 60, &NICHTS);
    let a = gehe(&mut s, 0, 0.0, tuer, 6);
    c.check(a.y < 0.3, || format!("durch die geschlossene Tür: {a:?}"));
    hin(&mut s, Vec3::new(5.6, 0.1, tuer));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 9, &NICHTS);
    c.check(peg(&s, 0).treppe() > 0.99, || format!("T fährt die Treppe nicht aus: {:.2}", peg(&s, 0).treppe()));
    let oben = gehe(&mut s, 0, 1.18, tuer, 12);
    c.check((oben.y - BODEN).abs() < 0.08 && (oben.x - 1.18).abs() < 0.2, || format!("über die Treppe hinein: {oben:?}"));
    c.check(s.in_einer_kabine() && s.kamera_nah && s.kamera_abstand == 0.0, || format!("in der Kabine steht die Kamera {:.2} m hinter der Figur", s.kamera_abstand));
    // ---- forward behind the pilots, back, down the aisle past the desks and the leader, between the racks to the bunks
    let weg = [(0.2, 15.65), (0.0, 16.1), (0.18, 17.5), (0.0, 16.1), (0.2, 15.65), (1.18, 15.2), (1.18, 13.9), (1.22, 11.3), (1.22, 8.7), (1.22, 6.0), (0.95, 4.9), (0.62, 3.6), (0.0, 3.05), (0.0, 1.0), (0.0, -1.3), (0.1, -2.5), (0.0, -4.3), (0.0, -5.4), (0.0, -7.8)];
    for (x, z) in weg {
        let l = gehe(&mut s, 0, x, z, 8);
        c.check((l.x - x).abs() < 0.18 && (l.z - z).abs() < 0.18 && (l.y - BODEN).abs() < 0.08, || format!("durch die Kabine nach {x:.2}, {z:.2}: {l:?}"));
    }
    // ---- the seats one reaches from the aisle: the pilot's, the desk at the aisle in each row, the leader's; up again into the aisle
    let pulte: Vec<(Vec3, bool)> = peg(&s, 0).pegasus().map(|k| k.0.pulte.iter().map(|x| (x.ort, x.leitung)).collect()).unwrap_or_default();
    c.check(pulte.len() == 10, || format!("{} Pulte statt neun und dem Platz der Leitung", pulte.len()));
    for sitz in [0, 1, 4, 7, 10] {
        let ort = match sitz {
            0 => Vec3::new(0.18, BODEN + 0.03, 17.70),
            10 => Vec3::new(0.45, BODEN + 0.03, pulte[9].0.z),
            n => Vec3::new(1.22, BODEN + 0.03, pulte[n - 1].0.z),
        };
        hin(&mut s, ort);
        lauf(&mut s, 20, &NICHTS);
        s.benutzen("panzer:0");
        lauf(&mut s, 5, &NICHTS);
        let am = if sitz == 0 { peg(&s, 0).platz == Platz::Fahrer } else { peg(&s, 0).am_pult() == Some(sitz - 1) };
        c.check(am, || format!("Sitz {sitz}: {:?} {:?}", peg(&s, 0).platz, peg(&s, 0).am_pult()));
        // (the two desks farther in: by F2, up from them into the same aisle)
        if (1..9).contains(&sitz) {
            s.tick(&Eingabe { platz: Some(1), ..NICHTS });
            c.check(peg(&s, 0).am_pult() == Some(sitz), || format!("F2 an Pult {sitz}: {:?}", peg(&s, 0).am_pult()));
        }
        c.check(s.panzer_aussteigen(), || format!("von Sitz {sitz} kommt man nicht hoch"));
        lauf(&mut s, 20, &NICHTS);
        let a = fuss(&s, 0);
        c.check((a - ort).length() < 0.4, || format!("von Sitz {sitz} steht man bei {a:?} statt {ort:?}"));
    }
    // ---- out again; the door shut behind him keeps him in
    let mut a = Vec3::ZERO;
    for (x, z) in [(0.95, 4.9), (1.22, 6.0), (1.22, 11.3), (1.18, 13.9), (1.18, tuer), (3.0, tuer), (5.6, tuer)] {
        a = gehe(&mut s, 0, x, z, 9);
    }
    c.check(a.y.abs() < 0.12 && a.x > 5.2, || format!("die Treppe hinunter: {a:?}"));
    lauf(&mut s, 60, &NICHTS);
    c.check(!s.in_einer_kabine() && !s.kamera_nah && s.kamera_abstand > 1.0, || format!("draußen steht die Kamera {:.2} m hinter der Figur", s.kamera_abstand));
    hin(&mut s, Vec3::new(1.18, BODEN + 0.03, tuer));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 9, &NICHTS);
    let a = gehe(&mut s, 0, 4.0, tuer, 5);
    c.check(peg(&s, 0).treppe() < 0.01 && a.x < 1.6 && a.y > BODEN - 0.2, || format!("durch die geschlossene Tür hinaus: {a:?}"));
    // ---- with the door open it does not roll: it shuts by itself
    s.benutzen("panzer:0");
    s.tick(&Eingabe { platz: Some(0), auf: true, ..NICHTS });
    lauf(&mut s, 60 * 5, &NICHTS);
    for _ in 0..60 * 25 {
        s.tick(&Eingabe { vor: if j(&s).hebel < 0.7 { 1.0 } else { 0.0 }, ..NICHTS });
    }
    c.check(!peg(&s, 0).offen && v(&s).length() > 10.0, || format!("mit offener Tür rollt sie: {:.1} m/s", v(&s).length()));
    Ok(())
}

fn p_raum(s: &Spiel) -> &'static game2_core::pegasus::Raum {
    peg(s, 0).raum()
}

fn sitze(c: &mut Ctx, _: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = oben(ART, 1500.0, 115.0, 0.5)?;
    let mut folge = Vec::new();
    for _ in 0..11 {
        s.tick(&Eingabe { platz: Some(1), ..NICHTS });
        lauf(&mut s, 6, &NICHTS);
        folge.push(p(&s).am_pult().unwrap_or(99));
    }
    c.check(folge == [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0], || format!("F2 geht die Pulte so durch: {folge:?}"));
    c.check(j(&s).selbst, || String::from("ohne Pilot am Steuer übernimmt der Copilot nicht"));
    let blick = |s: &Spiel| p(s).ansicht(&s.sim).map(|v| (lage(s).inverse_transform_point(v.eye), lage(s).rot.inverse_rotate(v.forward)));
    let (auge, vorn) = blick(&s).ok_or("keine Ansicht am Pult")?;
    c.check((auge - Vec3::new(0.51, 4.44, 10.68)).length() < 0.1 && vorn.z > 0.9, || format!("am ersten Pult: Auge {auge:?}, Blick {vorn:?}"));
    s.tick(&Eingabe { platz: Some(2), ..NICHTS });
    c.check(p(&s).platz == Platz::Kommandant && blick(&s).is_some_and(|b| b.0.length() > 35.0), || format!("F3 zeigt sie nicht von außen: {:?}", blick(&s)));
    s.tick(&Eingabe { platz: Some(0), ..NICHTS });
    c.check(p(&s).platz == Platz::Fahrer && blick(&s).is_some_and(|b| (b.0 - Vec3::new(0.55, 4.58, 18.74)).length() < 0.05), || format!("F1 ist nicht der Platz des Piloten: {:?}", blick(&s)));
    // (no ejection seat)
    for _ in 0..4 {
        s.tick(&Eingabe { benutzen: true, ..NICHTS });
        lauf(&mut s, 10, &NICHTS);
    }
    c.check(s.modus == Modus::ImPanzer && s.schirm.is_none(), || String::from("aus der E-3A wird man hinausgeschleudert"));
    Ok(())
}

fn platz(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = am_platz(ART, g)?;
    let l = lage(&s).pos;
    c.check((l - Vec3::new(flugplatz::LINIE_X, PLATZ_Y, STAND_Z)).length() < 0.6, || format!("sie steht bei {l:?}"));
    // (nothing within its wings)
    let nah = s.gefecht.as_ref().map(|gf| gf.panzer.iter().filter(|q| q.bau.art != ART).map(|q| { let o = q.lage(&s.sim).pos - l; (sqrt(o.x * o.x + o.z * o.z), q.bau.art) }).min_by(|x, y| x.0.total_cmp(&y.0))).unwrap_or_default().ok_or("sie steht allein")?;
    c.check(nah.0 > 26.0, || format!("{} steht nur {:.0} m neben ihr", nah.1.name(), nah.0));
    lauf(&mut s, 60 * 6, &NICHTS);
    let mut da = true;
    for (x, z, tempo, nah) in [(-1013.0, STAND_Z + 8.0, 5.0, 8.0), (-1030.0, STAND_Z + 52.0, 6.0, 9.0), (-1030.0, 735.0, 16.0, 12.0), (-1046.0, 786.0, 5.0, 9.0), (-1102.0, 785.0, 6.0, 9.0), (BAHN_X, 730.0, 5.0, 9.0)] {
        da &= rollen_nach(&mut s, x, z, tempo, nah);
    }
    rollen_nach(&mut s, BAHN_X, 600.0, 7.0, 8.0);
    let l = lage(&s).pos;
    c.check(da && p(&s).schaden.struktur > 0.999 && (l.x - BAHN_X).abs() < 12.0, || format!("sie rollt nicht zur Startbahn, sie steht bei {:.0}, {:.0}, {:.0} %", l.x, l.z, 100.0 * p(&s).schaden.struktur));
    // ---- up with the autopilot chosen: its race track
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    let z0 = lage(&s).pos.z;
    while !p(&s).zerstoert() && j(&s).boden && lage(&s).pos.z > BAHN_Z[0] {
        let o = lage(&s).pos;
        let hoch = if v(&s).length() > 66.0 { 8.0 } else { 0.0 };
        zeigen(&mut s, ((BAHN_X - o.x) * 0.15).clamp(-4.0, 4.0), hoch);
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
    }
    let weg = z0 - lage(&s).pos.z;
    let mut tief = f64::MAX;
    for _ in 0..60 * 200 {
        s.tick(&NICHTS);
        let o = lage(&s).pos;
        tief = tief.min(o.y - g.hoehe(o.x, o.z));
    }
    let m = halten(&mut s, 200);
    c.check(!p(&s).zerstoert() && j(&s).selbst && m[0] < 200.0 && m[1] < 40.0, || format!("um den Platz: {:.0} m neben der Bahn, {:.0} m neben der Höhe", m[0], m[1]));
    // ---- round to the south and down on the runway
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    for (x, z, y) in [(-5200.0, 1500.0, 900.0), (-4400.0, 6800.0, 520.0), (BAHN_X, 8000.0, 420.0)] {
        for _ in 0..60 * 160 {
            let o = lage(&s).pos;
            let d = Vec3::new(x - o.x, 0.0, z - o.z);
            if d.length() < 800.0 {
                break;
            }
            zeigen(&mut s, atan2(d.x, -d.z) / GRAD, (atan2(y - o.y, 1500.0) / GRAD).clamp(-9.0, 10.0));
            let t = v(&s).length();
            s.tick(&Eingabe { vor: if t < 105.0 { 1.0 } else if t > 115.0 { -1.0 } else { 0.0 }, ..NICHTS });
        }
    }
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    let (o, sinkt, rollt) = hinunter(&mut s, BAHN_X, BAHN_Z[1] - flugplatz::AUFSETZEN, PLATZ_Y);
    c.check(j(&s).boden && (o.x - BAHN_X).abs() < 12.0 && o.z < BAHN_Z[1] && o.z > 0.0, || format!("sie setzt bei {:.0}, {:.0} auf", o.x, o.z));
    c.check(p(&s).schaden.struktur > 0.99 && v(&s).length() < 0.4 && lage(&s).pos.z > BAHN_Z[0], || format!("sie kommt auf der Bahn nicht zum Stehen ({rollt:.0} m, {:.0} %)", 100.0 * p(&s).schaden.struktur));
    mit(&mut s, |j| j.hebel = 0.0);
    // ---- the door down, out over the stairs
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 9, &NICHTS);
    s.tick(&Eingabe { platz: Some(1), ..NICHTS });
    let auf = s.panzer_aussteigen();
    let n = s.gefecht.as_ref().map_or(0, |g| g.mein);
    let mut a = Vec3::ZERO;
    for (x, z) in [(1.22, 11.3), (1.18, 13.9), (1.18, 15.35), (5.6, 15.35)] {
        a = gehe(&mut s, n, x, z, 12);
    }
    c.check(auf && a.x > 5.2 && a.y < 0.3, || format!("nach der Landung hinaus: {a:?}"));
    c.note(&format!("auf dem Platz: Start nach {weg:.0} m, danach nie tiefer als {tief:.0} m, Rennbahn {:.0} m daneben, Landung bei z = {:.0} mit {sinkt:.1} m/s Sinken, steht nach {rollt:.0} m", m[0], o.z));
    Ok(())
}

/// blown up on its stand: the tail torn off lies on the ground, not in it (WRACK_HECK: where the burnt wreck's model has it)
fn wrack(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(g)?;
    let n = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == ART)).ok_or("keine E-3A auf dem Platz")?;
    if let Some(g) = s.gefecht.as_mut() {
        g.beenden(&mut s.sim, n, game2_core::panzer::Ende::Ausgebrannt, true);
    }
    lauf(&mut s, 60 * 30, &NICHTS);
    let heck = peg(&s, n).stand(&s.sim).turm_ab.ok_or("ihr Heck reißt nicht ab")?;
    // (the lowest of the tail in the wreck's model)
    let fuss = heck.transform_point(Vec3::new(0.0, 2.29, -18.42));
    let ueber = fuss.y - g.hoehe(fuss.x, fuss.z);
    let steht = heck.rot.rotate(Vec3::Y).y;
    c.check(ueber.abs() < 0.45 && steht > 0.94, || format!("das abgerissene Heck liegt {ueber:.2} m über dem Boden, geneigt um {steht:.2}"));
    c.note(&format!("das abgerissene Heck: {ueber:.2} m über dem Boden, {steht:.3}"));
    Ok(())
}

// ---- what it sees

/// it stands on its place again, its wheels down, its engines idle
pub fn auf_den_platz(s: &mut Spiel, n: usize) {
    let Some((p, o)) = s.gefecht.as_mut().map(|g| (&mut g.panzer[n], g.aufstellung[n].1)) else { return };
    if let Some(k) = p.kabine_mut() {
        k.bahn.an = false;
    }
    if let Some(f) = p.flug.as_mut() {
        (f.luft, f.ueber) = (false, 0.0);
        if let Some(j) = f.jet.as_mut() {
            (j.boden, j.unten, j.fahrwerk, j.hebel, j.gas) = (true, true, 1.0, 0.0, [0.0; 2]);
        }
    }
    let (k, m, rot) = (p.koerper, p.bau.mitte, Quat::from_axis_angle(Vec3::Y, o.1 + core::f64::consts::PI));
    s.sim.set_iso(k, Iso::new(o.0 + rot.rotate(m), rot));
    s.sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
}

/// a helicopter is put where it flies, once a tick: its place, its speed over the ground
fn hubschrauber(s: &mut Spiel, i: usize, g: &Gelaende, ort: Vec3, v: Vec3) {
    let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)) else { return };
    if let Some(f) = p.flug.as_mut() {
        (f.luft, f.dreht, f.ueber) = (true, 1.0, ort.y - g.hoehe(ort.x, ort.z));
    }
    let (k, m) = (p.koerper, p.bau.mitte);
    s.sim.set_iso(k, Iso::new(ort + m, Quat::IDENTITY));
    s.sim.set_velocity(k, v, Vec3::ZERO);
}

/// round the area on a wide circle, `n` planes one behind the other
fn kreisen(s: &mut Spiel, n: usize, w: f64) {
    for i in 0..n {
        let (sn, cs) = sincos(w + 2.1 * i as f64);
        let (r, h) = if i == 0 { (2300.0, 1700.0) } else { (1700.0, 900.0) };
        fuehren_nr(s, i, Vec3::new(r * sn, h, r * cs), Vec3::new(cs, 0.0, -sn));
    }
}

fn hoehe_von(s: &Spiel, i: usize) -> f64 {
    s.gefecht.as_ref().map_or(0.0, |g| g.panzer[i].lage(&s.sim).pos.y)
}

fn fliegt(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // ---- one of the other side that flies a straight way, one's own beside it, one parked
    let mut s = spiel_mit(g, &[ART], &[(Art::Mi28N, -900.0, -500.0), (Art::UhTiger, -900.0, -300.0), (Art::Ka52, 300.0, -600.0)])?;
    if let Some(g) = s.gefecht.as_mut() {
        g.panzer[2].seite = 0;
    }
    let (x0, tempo) = (-900.0, 42.0);
    let mut erst = None;
    let (mut springt, mut letzter, mut nr) = (0.0f64, [0.0f64; 2], 0);
    let sekunden = 40;
    for k in 0..60 * sekunden {
        let t = f64::from(k) * DT;
        kreisen(&mut s, 1, 0.05 * t);
        for (i, z) in [(1, -500.0), (2, -300.0)] {
            let x = x0 + tempo * t;
            hubschrauber(&mut s, i, g, Vec3::new(x, g.hoehe(x, z) + 90.0, z), Vec3::new(tempo, 0.0, 0.0));
        }
        // (held down: it would take off for the practice)
        hubschrauber(&mut s, 3, g, Vec3::new(300.0, g.hoehe(300.0, -600.0) + 0.02, -600.0), Vec3::ZERO);
        s.tick(&NICHTS);
        if let Some(f) = a(&s).funde.iter().find(|f| f.gemeldet && f.spur.is_some()) {
            erst.get_or_insert(t);
            // (between two turns it goes on without a jump)
            if nr == f.nr && f.spur.as_ref().is_some_and(|x| x.seit > 0.1) {
                springt = springt.max((f.ort[0] - letzter[0]).abs() + (f.ort[1] - letzter[1]).abs());
            }
            (letzter, nr) = (f.ort, f.nr);
        }
    }
    let wer: Vec<usize> = a(&s).funde.iter().filter(|f| f.spur.is_some()).map(Fund::wessen).collect();
    c.check(wer == [1], || format!("auf dem Radar sind {wer:?} statt nur der Mi-28N, die fliegt"));
    let f = a(&s).funde.iter().find(|f| f.wessen() == 1).copied().ok_or("die fliegende Mi-28N ist nicht gefunden")?;
    let t = f.spur.ok_or("sie hat keine Spur")?;
    let erst = erst.unwrap_or(999.0);
    let ab = daneben(&s, &f).0;
    let auf = (t.hoehe - hoehe_von(&s, 1)).abs();
    let (kurs, v) = t.kurs();
    c.check((2..=5).contains(&t.treffer), || format!("in {sekunden} s, vier Umläufen, hat der Strahl sie {} Mal getroffen", t.treffer));
    c.check(erst < 25.0, || format!("nach {erst:.0} s ist sie erst auf der Karte"));
    c.check(ab < 130.0 && auf < 60.0, || format!("{ab:.0} m daneben, die Höhe um {auf:.0} m"));
    c.check((v - tempo).abs() < 14.0 && (kurs - 0.5 * core::f64::consts::PI).abs() < 0.35, || format!("Tempo {v:.0} statt {tempo:.0} m/s, Kurs {:.0} statt 90 Grad", kurs / GRAD));
    c.check(springt < 1.5 && f.wissen >= KLASSE_AB && Klasse::von(Art::Mi28N) == Klasse::Hubschrauber && !matches!(f.kenntnis(), Kenntnis::Signal), || format!("sie springt um {springt:.1} m, {:?}", f.kenntnis()));
    // ---- it goes down: after a while the radar has lost it; if it still talks it is a sender on the ground
    let x = x0 + tempo * f64::from(sekunden);
    for k in 0..(60.0 * (VERLOREN + 15.0)) as i32 {
        kreisen(&mut s, 1, 2.0 + 0.05 * f64::from(k) * DT);
        for (i, x, z) in [(1, x, -500.0), (3, 300.0, -600.0)] {
            hubschrauber(&mut s, i, g, Vec3::new(x, g.hoehe(x, z) + 0.02, z), Vec3::ZERO);
        }
        s.tick(&NICHTS);
    }
    c.check(a(&s).funde.iter().all(|f| f.spur.is_none()), || String::from("gelandet ist sie nach einer Minute noch auf dem Radar"));
    // ---- how often the beam finds one: high, low and slow, behind the hills far off, beyond its reach
    let quote = |weit: f64, hoch: f64, ueber: f64, v: f64| -> Result<f64, String> {
        let mut s = spiel_mit(g, &[ART], &[(Art::Mi28N, 100.0, -700.0)])?;
        let q = Vec3::new(100.0, g.hoehe(100.0, -700.0) + ueber, -700.0);
        let (mut treffer, mut vorher) = (0, 0);
        for k in 0..60 * 100 {
            let w = 0.03 * f64::from(k) * DT;
            let (sn, cs) = sincos(w);
            fuehren_nr(&mut s, 0, Vec3::new(q.x + weit * sn, hoch, q.z + weit * cs), Vec3::new(cs, 0.0, -sn));
            hubschrauber(&mut s, 1, g, q, Vec3::new(v, 0.0, 0.0));
            s.tick(&NICHTS);
            let n = a(&s).funde.iter().filter_map(|f| f.spur).map(|x| x.treffer).sum::<u32>();
            // (a track given up begins again at one)
            treffer += if n > vorher { n - vorher } else if n < vorher { n } else { 0 };
            vorher = n;
        }
        Ok(f64::from(treffer) / 10.0)
    };
    let q = [quote(3000.0, 1700.0, 120.0, 40.0)?, quote(3000.0, 1700.0, 5.0, 0.0)?, quote(12_500.0, 1700.0, 5.0, 0.0)?, quote(15_500.0, 1700.0, 120.0, 40.0)?];
    // (the same aircraft twice, once with the radar so low that the woods and hills are between them)
    let tief = [quote(4000.0, 1700.0, 15.0, 40.0)?, quote(4000.0, 130.0, 15.0, 40.0)?];
    c.check(tief[0] >= 0.8 && tief[1] < 0.8 * tief[0], || format!("über die Hügel hinweg findet er {:.1} je Umlauf, durch sie hindurch {:.1}", tief[0], tief[1]));
    c.check(q[0] >= 0.9 && q[1] < 0.6 * q[0] && q[2] <= 0.2 && q[3] == 0.0, || format!("der Strahl findet so oft: hoch {:.1}, tief und langsam {:.1}, dabei weit weg {:.1}, außer Reichweite {:.1}", q[0], q[1], q[2], q[3]));
    c.note(&format!("ein Hubschrauber: nach {erst:.0} s auf der Karte, {ab:.0} m daneben, Höhe {auf:.0} m, Tempo {v:.0} statt {tempo:.0} m/s; je Umlauf gefunden: hoch {:.1}, tief und langsam {:.1}, dabei weit weg {:.1}", q[0], q[1], q[2]));
    Ok(())
}

fn radar(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let ein = [(Art::Mi28N, -300.0, -500.0), (Art::T90M, 150.0, -450.0)];
    let fliegen = |s: &mut Spiel, sekunden: i32, e: &Eingabe| {
        for k in 0..60 * sekunden {
            let t = f64::from(k) * DT;
            kreisen(s, 1, 0.05 * t);
            hubschrauber(s, 1, g, Vec3::new(-300.0, g.hoehe(-300.0, -500.0) + 80.0, -500.0 + 30.0 * t), Vec3::new(0.0, 0.0, 30.0));
            s.tick(e);
        }
    };
    // ---- its aerial shot away: it hears, it does not see
    let mut s = spiel_mit(g, &[ART], &ein)?;
    fliegen(&mut s, 1, &NICHTS);
    c.check(a(&s).radar && a(&s).an, || String::from("ihr Radar ist in der Luft nicht an"));
    let strahl = a(&s).strahl;
    fliegen(&mut s, 1, &NICHTS);
    c.check((game2_core::awacs::rund(a(&s).strahl - strahl) - 0.628).abs() < 0.05, || format!("der Strahl dreht in einer Sekunde um {:.2}", a(&s).strahl - strahl));
    if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(0)) {
        let bau = p.bau.clone();
        for (k, m) in bau.module.iter().enumerate() {
            if m.teil == game2_core::bauart::Teil::Optik {
                p.schaden.teile[k] = 0.0;
            }
        }
    }
    fliegen(&mut s, 60, &NICHTS);
    c.check(!a(&s).radar && a(&s).an && a(&s).funde.iter().all(|f| f.spur.is_none()), || String::from("ohne Antenne sieht das Radar noch etwas"));
    // ---- T at a desk: radio, radar, aircraft, everything; only here
    let mut s = spiel_mit(g, &[ART], &ein)?;
    fliegen(&mut s, 1, &Eingabe { platz: Some(1), ..NICHTS });
    let mut folge = Vec::new();
    for _ in 0..4 {
        kreisen(&mut s, 1, 0.0);
        s.tick(&Eingabe { auf: true, ..NICHTS });
        folge.push(a(&s).suche.band);
    }
    c.check(folge == [Some(Band::Funk), Some(Band::Radar), Some(Band::Luft), None], || format!("T am Pult: {folge:?}"));
    Ok(())
}

/// what it finds on the whole area in four minutes: the same on Windows and Linux.  (A vehicle's radio goes by its number: it changes when app.rs
/// puts others before it)
const SUMME: u64 = 0x7F2C_24F5_BEE5_6E9A;

fn uebung(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(g)?;
    let n = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == ART)).ok_or("keine E-3A")?;
    s.benutzen(&format!("panzer:{n}"));
    s.tick(&NICHTS);
    // (how far off the marks of the aircraft are, once a second)
    let mut weit: Vec<f64> = Vec::new();
    let mut kreis = |s: &mut Spiel, sekunden: u32, w: &mut f64, weg: f64| {
        for k in 0..60 * sekunden {
            *w += 115.0 * DT / 2300.0;
            let (sn, cs) = sincos(*w);
            fuehren_nr(s, n, Vec3::new(2300.0 * sn, 1700.0, weg + 2300.0 * cs), Vec3::new(cs, 0.0, -sn));
            s.tick(&NICHTS);
            if k % 60 == 0 {
                weit.extend(a(s).funde.iter().filter(|f| f.gemeldet && f.spur.is_some()).map(|f| daneben(s, f).0));
            }
        }
    };
    let mut w = 0.0;
    let mut zeilen = Vec::new();
    let mut hoch = 0;
    for minute in 1..=4 {
        kreis(&mut s, 60, &mut w, 0.0);
        let f = &a(&s).funde;
        let oben = f.iter().filter(|f| f.spur.is_some()).count();
        hoch = hoch.max(oben);
        zeilen.push(format!("nach {minute} min {} Funde, {} auf der Karte, {oben} in der Luft, {} mit Namen", f.len(), a(&s).gemeldet().count(), f.iter().filter(|f| f.wissen >= ART_AB).count()));
    }
    let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    let rot: Vec<usize> = (0..gf.panzer.len()).filter(|&i| gf.panzer[i].seite == 1 && gf.panzer[i].bau.art.fliegt() && gf.panzer[i].jet().is_none() && gf.aufstellung[i].1 .0.z < 300.0).collect();
    let in_der_luft = rot.iter().filter(|&&i| gf.panzer[i].flug.as_ref().is_some_and(|f| f.luft && f.ueber > 15.0)).count();
    c.check(!rot.is_empty() && in_der_luft == rot.len(), || format!("von {} Hubschraubern der Gegner fliegen {in_der_luft}", rot.len()));
    c.check(hoch == rot.len(), || format!("auf dem Radar sind {hoch} von {}", rot.len()));
    c.check(gf.panzer.iter().all(|p| !p.zerstoert() && p.schaden.struktur > 0.99), || String::from("in der Übung geht etwas zu Bruch"));
    let z = summe(a(&s));
    c.check(z == SUMME, || format!("die Funde haben die Summe {z:#018x} statt {SUMME:#018x}"));
    weit.sort_by(f64::total_cmp);
    let teil = |x: usize| weit.get(weit.len() * x / 10).copied().unwrap_or(999.0);
    c.check(teil(5) < 160.0 && teil(9) < 320.0, || format!("die Luftziele liegen {:.0} m daneben, jedes zehnte Mal über {:.0} m", teil(5), teil(9)));
    // ---- it stands on its place again: they come down where they are
    auf_den_platz(&mut s, n);
    lauf(&mut s, 60 * 60, &NICHTS);
    let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    let unten = rot.iter().filter(|&&i| gf.panzer[i].flug.as_ref().is_some_and(|f| !f.luft) && gf.panzer[i].schaden.struktur > 0.99).count();
    c.check(!a(&s).an && unten == rot.len(), || format!("nach ihrer Landung stehen {unten} von {} Hubschraubern heil am Boden", rot.len()));
    for z in zeilen {
        c.note(&z);
    }
    c.note(&format!("Luftziele meist {:.0} m daneben, jedes zehnte Mal über {:.0} m; {unten} von {} wieder gelandet; Summe {z:#018x}", teil(5), teil(9), rot.len()));
    Ok(())
}

fn zusammen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let andere = [(Art::T90M, 150.0, -450.0), (Art::Bmp3, -400.0, 100.0), (Art::Gepard, 500.0, -800.0), (Art::Leopard, -700.0, -700.0), (Art::Puma, 700.0, 100.0)];
    // (always both, the E-3A is number 1; who does not fly stands on its place and hears nothing. A vehicle talks by its number: the same game)
    let mut werte = Vec::new();
    for flieger in [&[0][..], &[1][..], &[0, 1][..]] {
        let mut s = spiel_mit(g, &[Art::Pegasus, ART], &andere)?;
        // (over the second minute, once a second: how large the ellipses are, how far off the finds really are)
        let (mut gross, mut ab, mut n) = (0.0, 0.0, 0.0);
        for k in 0..60 * 120 {
            let w = 0.05 * f64::from(k) * DT;
            for &i in flieger {
                let (sn, cs) = sincos(w + 1.6 * i as f64);
                let (r, h) = if i == 1 { (2300.0, 1700.0) } else { (1700.0, 900.0) };
                fuehren_nr(&mut s, i, Vec3::new(r * sn, h, r * cs), Vec3::new(cs, 0.0, -sn));
            }
            s.tick(&NICHTS);
            if k >= 60 * 60 && k % 60 == 0 {
                for (d, e) in a(&s).funde.iter().map(|f| daneben(&s, f)) {
                    (gross, ab, n) = (gross + e, ab + d, n + 1.0);
                }
            }
        }
        let f = &a(&s).funde;
        werte.push((f.len(), f.iter().map(|f| f.peilungen).sum::<u32>(), gross / f64::max(n, 1.0), ab / f64::max(n, 1.0)));
    }
    let [p, e, b] = werte[..] else { return Err(String::from("drei Läufe")) };
    c.check(b.0 == 5 && b.1 > p.1.max(e.1) && b.2 < p.2.min(e.2), || format!("zusammen {b:?}, der Pegasus {p:?}, die E-3A {e:?} (Funde, Peilungen, Ellipse)"));
    c.check(p.2 < e.2, || format!("am Boden ist die E-3A genauer als der Pegasus: {:.0} gegen {:.0} m", e.2, p.2));
    // ---- the red side has it too
    let mut s = spiel_mit(g, &[ART], &[(Art::Mi28N, -300.0, -500.0), (Art::UhTiger, -300.0, -300.0)])?;
    if let Some(g) = s.gefecht.as_mut() {
        g.seite = 1;
        (g.panzer[0].seite, g.panzer[1].seite, g.panzer[2].seite) = (1, 1, 0);
    }
    for k in 0..60 * 30 {
        let t = f64::from(k) * DT;
        kreisen(&mut s, 1, 0.05 * t);
        for (i, z) in [(1, -500.0), (2, -300.0)] {
            hubschrauber(&mut s, i, g, Vec3::new(-300.0 + 30.0 * t, g.hoehe(-300.0 + 30.0 * t, z) + 80.0, z), Vec3::new(30.0, 0.0, 0.0));
        }
        s.tick(&NICHTS);
    }
    let wer: Vec<usize> = a(&s).funde.iter().filter(|f| f.spur.is_some()).map(Fund::wessen).collect();
    c.check(wer == [2], || format!("für Rot sieht das Radar {wer:?} statt den Tiger"));
    c.note(&format!("nach zwei Minuten (Funde, Peilungen, Ellipse, Abstand in m): Pegasus {} {} {:.0} {:.0}, E-3A {} {} {:.0} {:.0}, beide {} {} {:.0} {:.0}", p.0, p.1, p.2, p.3, e.0, e.1, e.2, e.3, b.0, b.1, b.2, b.3));
    Ok(())
}

fn gefecht(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let bau = |mit: bool| -> Result<Spiel, String> {
        let mut s = spiel_mit(g, &[ART], &[(Art::Mi28N, 60.0, -900.0), (Art::Bmp3, 160.0, -900.0), (Art::T90M, 260.0, -900.0)])?;
        for (x, a) in [(0.0, Art::Leopard), (120.0, Art::Gepard)] {
            let o = (Vec3::new(x, g.hoehe(x, 500.0) + 0.05, 500.0), 0.0);
            s.panzer_dazu(a, o, o);
            if let Some(g) = s.gefecht.as_mut() {
                g.partei(0);
            }
        }
        if mit {
            fuehren_nr(&mut s, 0, Vec3::new(0.0, 1700.0, 2800.0), Vec3::new(1.0, 0.0, 0.0));
            if let Some(k) = s.gefecht.as_mut().and_then(|g| g.panzer[0].kabine_mut()) {
                (k.bahn.an, k.besetzt) = (true, true);
            }
        }
        s.tick(&Eingabe { gefecht: true, ..NICHTS });
        Ok(s)
    };
    let (mut ohne, mut mit) = (bau(false)?, bau(true)?);
    let mut sah = 0;
    for _ in 0..60 * 45 {
        ohne.tick(&NICHTS);
        mit.tick(&NICHTS);
        sah += u32::from(a(&mit).funde.iter().any(|f| f.gemeldet && f.spur.is_some()));
    }
    c.check(!a(&ohne).an && !a(&ohne).radar && a(&ohne).funde.is_empty(), || String::from("am Boden sieht die E-3A etwas"));
    c.check(a(&mit).an && a(&mit).radar && !a(&mit).uebung && sah > 60, || format!("im Gefecht ist der Hubschrauber nur {sah} Takte auf dem Radar"));
    c.check(mit.gefecht.as_ref().is_some_and(|g| g.panzer[0].kreist() && g.an), || String::from("im Gefecht fliegt sie nicht weiter"));
    c.note(&format!("im Gefecht: {:.0} von 45 s ein Luftziel auf der Karte", f64::from(sah) * DT));
    // ---- empty on its place nobody goes for it; with a crew it is a target like the others
    let mut ziel = [0; 2];
    for (k, n) in ziel.iter_mut().enumerate() {
        let mut s = spiel_mit(g, &[ART], &[(Art::T90M, -760.0, -324.0)])?;
        // (far off one of its own that fights: without one the fight would be over at once)
        let o = (Vec3::new(900.0, g.hoehe(900.0, 900.0) + 0.05, 900.0), 0.0);
        s.panzer_dazu(Art::Leopard, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(0);
        }
        // (the fight begins with everything new on its place)
        s.tick(&Eingabe { gefecht: true, ..NICHTS });
        s.panzer_aussteigen();
        if let Some(x) = s.gefecht.as_mut().and_then(|g| g.panzer[0].kabine_mut()) {
            x.besetzt = k == 1;
        }
        for _ in 0..60 * 20 {
            s.tick(&NICHTS);
            *n += u32::from(s.gefecht.as_ref().is_some_and(|g| g.ki[1].ziel == Some(0)));
        }
    }
    c.check(ziel[0] == 0 && ziel[1] > 120, || format!("auf ihrem Platz ist sie leer {} Takte lang ein Ziel, besetzt {}", ziel[0], ziel[1]));
    Ok(())
}

fn schirme(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use crate::schirme::{bilder, dauer, probe, Lage, Maler};
    c.check(bilder(ART) == 6 && bilder(Art::Pegasus) == 5, || format!("Bilder: E-3A {}, Pegasus {}", bilder(ART), bilder(Art::Pegasus)));
    let mut maler = Maler::neu();
    let mut alle = Vec::new();
    for stumm in [false, true] {
        let mut s = spiel_mit(g, &[ART], &[(Art::Mi28N, -300.0, -500.0), (Art::T90M, 150.0, -450.0)])?;
        if stumm {
            let o = (Vec3::new(100.0, g.hoehe(100.0, 820.0) + 0.05, 820.0), 0.0);
            s.panzer_dazu(Art::Ka52, o, o);
            if let Some(g) = s.gefecht.as_mut() {
                g.partei(1);
            }
        }
        kreisen(&mut s, 1, 0.0);
        s.tick(&NICHTS);
        let leer = Lage::von(&s).ok_or("die Bildschirme haben keinen Stand")?;
        for k in 0..60 * 40 {
            let t = f64::from(k) * DT;
            kreisen(&mut s, 1, 0.05 * t);
            hubschrauber(&mut s, 1, g, Vec3::new(-300.0 + 30.0 * t, g.hoehe(-300.0 + 30.0 * t, -500.0) + 80.0, -500.0), Vec3::new(30.0, 0.0, 0.0));
            s.tick(&NICHTS);
        }
        let voll = Lage::von(&s).ok_or("die Bildschirme haben keinen Stand")?;
        c.check(voll.art == ART && voll.radar && voll.funde.iter().any(|f| f.spur.is_some()), || format!("auf den Bildschirmen: {} Funde, Radar {}", voll.funde.len(), voll.radar));
        for n in 0..bilder(ART) {
            let (x, y) = (maler.malen(n, &leer, Some(g)), maler.malen(n, &voll, Some(g)));
            c.check(x.px != y.px, || format!("Bildschirm {n} ändert sich nicht"));
            let (f, m) = probe(&y);
            c.check(f <= 110 && m < 1.5, || format!("Bildschirm {n}: die schnellen Blöcke liegen um höchstens {f} von 255 daneben, im Mittel {m:.2}"));
            alle.push(y);
            if stumm && n == 5 {
                let z = (0..3).map(|_| dauer(&mut maler, n, &voll, Some(g))).min_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1]))).unwrap_or_default();
                c.note(&format!("die Luftlage neu: gemalt {:.2} ms, gepackt {:.2} ms", z[0], z[1]));
            }
        }
        let _ = wo(&s, 0);
    }
    for n in 0..6 {
        c.check(alle[n].px == alle[n + 6].px, || format!("Bildschirm {n} verrät einen Hubschrauber, der nicht gefunden ist"));
    }
    Ok(())
}
