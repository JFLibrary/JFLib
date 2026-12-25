// t_raeumen -- (Munster, military round 3) game2 --test raeumen: the clearing lane, its mines, the clearing lines and the mine ploughs, without a
// window, driven by the game's own input
//
//   bahn     the ground is level there, nothing else stands or grows there, the mines lie in the two fields, half of them half in the ground;
//            both tanks and a lorry wait at the start; no way of the crews goes over it, none of them drives there in a fight
//   ohne     a Leopard on either lane of either field without anybody having cleared it: a mine goes off, its track is torn; a wheeled
//            vehicle: a flat tyre; the player on foot: nothing
//   schnur   for both tanks: not while it drives; the key let go folds all up again; the lids, then the launcher; the rocket pulls the line over
//            the field, it hangs through, lies where the picture showed it; the seconds until it goes off; a lane as wide as said, the mines beside
//            it still there; the Leopard drives through unhurt; the second line, no third; the lorry brings new ones
//   nah      who stands beside the line when it goes off is hurt, who keeps away is not
//   pflug    for both: through the field with the plough down: no mine goes off, none is gone, they lie at the side; a furrow with banks; the
//            Leopard behind it unhurt; with the plough up it loses its track itself
//   neu      R: every mine at its place, the ground level, the lines there again

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::minen::{abstand, MINE_R};
use game2_core::munster::Gelaende;
use game2_core::raeumbahn as rb;
use game2_core::raeumschnur::{vorschau, Leine, Phase, Raeumen, FLUGZEIT, GASSE, LADUNG, NACHLADEN, PUNKTE, WARNUNG};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::math::sqrt;
use physics::Vec3;

use crate::t_ladung::strecke;
use crate::t_panzer::{lage, lauf, p};
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

/// the tanks that clear
const RAEUMER: [&str; 2] = ["keiler", "m1150_abv"];

fn art(name: &str) -> Result<Art, String> {
    Art::ALLE.into_iter().find(|a| a.datei() == name).ok_or_else(|| format!("{name} gibt es nicht"))
}

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    // (`--teil NAME`: only one of them, so that they can run side by side)
    let teil = crate::nur_teil();
    let mut lauf = |n: &str, f: &mut dyn FnMut(&mut Ctx) -> Result<(), String>| {
        if teil.as_deref().is_none_or(|t| t == n) {
            if let Err(e) = f(c) {
                c.check(false, || format!("{n}: {e}"));
            }
        }
    };
    lauf("bahn", &mut |c| bahn(c, &g));
    lauf("ohne", &mut |c| ohne(c, &g));
    for (k, n) in RAEUMER.into_iter().enumerate() {
        lauf(&format!("{n}_schnur"), &mut |c| schnur(c, &g, n, k));
        lauf(&format!("{n}_pflug"), &mut |c| pflug(c, &g, n, k));
    }
    lauf("nah", &mut |c| nah(c, &g));
    lauf("schrift", &mut |c| schrift(c));
}

/// (2026-12-25) the sign ÜBUNGSMINEN keeps its dots in every level as long as they are more than a line and a half of a view of 1080: the levels made for a car
/// of 4 m left them out from six metres on
fn schrift(c: &mut Ctx) -> Result<(), String> {
    let Some(o) = crate::welt::munster().map(|w| format!("{w}/munster_raeumschild")).filter(|o| plat::file_exists(&format!("{o}/model.glb")) == 1) else {
        c.note("SKIP schrift: not baked");
        return Ok(());
    };
    // (raeumbahn.jfs: letters 58 mm high from 1.118 m on, the dots above them)
    const OBEN: f32 = 1.118 + 0.058;
    let d = crate::fuhrpark::Lader::neu(alloc::vec![(o, Some(Arc::new(|_: &str| Some(String::from("alles")))))]).naechstes()?.ok_or("kein Modell")?;
    let mut stufen = 0;
    for (stoff, voll, liste) in d.stufen().filter(|t| t.0 == "farbe_schwarz") {
        let hoch = |v: &[[f32; 3]]| v.iter().filter(|p| p[1] < 1.25).fold(0.0f32, |a, p| a.max(p[1]));
        let punkte = hoch(voll) - OBEN;
        c.check(punkte > 0.01, || format!("{stoff}: über den Buchstaben nur {punkte} m"));
        let mass = (0..3).map(|k| voll.iter().fold(f32::MIN, |a, p| a.max(p[k])) - voll.iter().fold(f32::MAX, |a, p| a.min(p[k])));
        let lang = sqrt(mass.map(|m| f64::from(m * m)).sum::<f64>()) as f32;
        for (unter, orte) in &liste {
            stufen += 1;
            let zeilen = punkte / lang * unter * 1080.0;
            c.check(zeilen < 1.5 || hoch(orte) > OBEN + 0.5 * punkte, || format!("{stoff}: ab {unter} der Bildhöhe ohne die Punkte des Ü, dort noch {zeilen:.1} Zeilen hoch"));
        }
    }
    c.check(stufen > 0, || String::from("das Schild hat keine Stufen für seine Schrift"));
    // ---- the levels of whatever carries lettering, from a mine to a hall: each is for further away than the one before it, all before the part is gone
    // (render3d takes no others, and there would be no training area)
    for n in ["raeumschild", "raeummine", "raeumtafel", "flussschild32", "halle", "stab", "unterstand_1", "container_kisten", "ladung_palette", "k_wegweiser_1", "lag_m67", "schiessnummer7"] {
        let Some(o) = crate::welt::munster().map(|w| format!("{w}/munster_{n}")).filter(|o| plat::file_exists(&format!("{o}/model.glb")) == 1) else {
            c.note(&format!("SKIP {n}: not baked"));
            continue;
        };
        let d = crate::fuhrpark::Lader::neu(alloc::vec![(o, Some(Arc::new(|_: &str| Some(String::from("alles")))))]).naechstes()?.ok_or("kein Modell")?;
        for (stoff, _, liste) in d.stufen() {
            let ab: Vec<f32> = liste.iter().map(|l| l.0).collect();
            let faellt = ab.windows(2).all(|w| w[1] < w[0]) && ab.last().is_none_or(|&u| u > crate::fuhrpark::WEG);
            c.check(faellt && ab.len() < render3d::LODS_MAX, || format!("{n}, {stoff}: Stufen ab {ab:?} der Bildhöhe"));
        }
    }
    Ok(())
}

/// the training area with these kinds alone: where, which way (0: north)
fn spiel(g: &Arc<Gelaende>, wer: &[(Art, f64, f64)]) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let inhalt = Arc::new(game2_core::inhalt::Inhalt::eingebaut()?);
    let mut s = Spiel::munster(&orte, inhalt, g.clone())?;
    for &(a, x, z) in wer {
        let o = (Vec3::new(x, g.hoehe(x, z) + 0.05, z), 0.0);
        s.panzer_dazu(a, o, o);
    }
    lauf(&mut s, 90, &NICHTS);
    Ok(s)
}

fn r(s: &Spiel) -> &Raeumen {
    &s.gefecht.as_ref().unwrap_or_else(|| unreachable!()).raeumen
}

fn einsteigen(s: &mut Spiel, n: usize) {
    if s.modus == Modus::ImPanzer {
        s.panzer_aussteigen();
    }
    s.benutzen(&format!("panzer:{n}"));
    lauf(s, 30, &NICHTS);
}

/// a vehicle to a place, facing north
fn hin(s: &mut Spiel, n: usize, x: f64, z: f64) {
    let y = s.karte.as_ref().map_or(0.0, |k| k.hoehe(x, z)) + 0.06;
    crate::t_anhaenger::hinsetzen(s, n, Vec3::new(x, y, z), 0.0);
    lauf(s, 45, &NICHTS);
}

/// what of a vehicle a mine hurts
fn heil(s: &Spiel, n: usize) -> bool {
    let q = &s.gefecht.as_ref().unwrap_or_else(|| unreachable!()).panzer[n].schaden;
    q.kette == [0.0; 2] && q.reifen == 0 && q.struktur > 0.999
}

/// the mines that a lane as wide as `halb` to both sides of x would still meet between two z
fn drin(s: &Spiel, x: f64, halb: f64, [von, bis]: [f64; 2]) -> usize {
    r(s).zahl([x - halb, bis, x + halb, von])
}

fn bahn(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // ---- the ground
    let mut ab = 0.0f64;
    for i in -8..=8 {
        for k in -40..=40 {
            ab = ab.max((g.hoehe(rb::PLATZ[0] + rb::PLATZ[2] * i as f64 / 8.0, rb::PLATZ[1] + rb::PLATZ[3] * k as f64 / 40.0) - rb::PLATZ_Y).abs());
        }
    }
    c.check(ab < 0.02, || format!("die Bahn ist bis {ab:.2} m uneben"));
    let baeume = g.baeume.iter().filter(|b| rb::abstand(b.ort.x, b.ort.z) < 5.0).count();
    let fremd: Vec<&str> = g.bauten.iter().filter(|b| rb::abstand(b.ort.x, b.ort.z) < 8.0 && !b.art.starts_with("raeum") && b.art != "igel").map(|b| b.art).collect();
    c.check(baeume == 0 && fremd.is_empty(), || format!("auf der Bahn stehen {baeume} Bäume und {fremd:?}"));
    for art in ["raeumband", "raeumschild", "raeumfahne", "raeumstart", "raeumtafel", "raeumtafel1", "raeumlinie", "raeumziel"] {
        c.check(g.bauten.iter().any(|b| b.art == art), || format!("{art} steht nicht an der Bahn"));
    }
    // ---- the mines
    let mut s = crate::t_munster::spiel(g)?;
    lauf(&mut s, 60, &NICHTS);
    let m = r(&s).minen.clone();
    let in_feld = |f: [f64; 2]| r(&s).zahl(rb::feld(f));
    let (a, b) = (in_feld(rb::PFLUG), in_feld(rb::SCHNUR));
    let halb = m.iter().filter(|m| m.tief > 0.03).count();
    c.check(a + b == m.len() && a > 60 && b > 60, || format!("in den Feldern liegen {a} und {b} von {} Minen", m.len()));
    c.check(3 * halb > m.len() && 3 * (m.len() - halb) > m.len(), || format!("{halb} von {} liegen halb in der Erde", m.len()));
    let hoch = m.iter().map(|m| (m.ort.y - g.hoehe(m.ort.x, m.ort.z)).abs()).fold(0.0, f64::max);
    c.check(hoch < 0.02, || format!("eine Mine liegt {hoch:.3} m neben dem Boden"));
    c.note(&format!("{a} Minen im Feld für den Pflug, {b} im Feld für die Schnur, {halb} halb in der Erde"));
    // ---- who waits there
    let f = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    let da = |n: &str| f.panzer.iter().filter(|p| { let o = p.lage(&s.sim).pos; p.bau.art.datei() == n && rb::abstand(o.x, o.z) < 6.0 }).count();
    c.check(da("keiler") == 1 && da("m1150_abv") == 1 && da("lkw_man_hx") == 1, || format!("am Start stehen {} Keiler, {} M1150, {} Lkw", da("keiler"), da("m1150_abv"), da("lkw_man_hx")));
    c.check(f.panzer.iter().filter(|p| p.bau.art.datei() == "keiler").count() == 1, || String::from("der Keiler steht auch woanders"));
    // ---- nobody else comes over it: the crews' ways, a fight's first minute
    let wege = game2_core::munster::wege(g, 40.0);
    let nah = wege.1.iter().filter(|(a, b)| (0..=10).any(|k| { let (p, q, u) = (wege.0[*a], wege.0[*b], k as f64 / 10.0); rb::abstand(p[0] + (q[0] - p[0]) * u, p[1] + (q[1] - p[1]) * u) < 5.0 })).count();
    c.check(!wege.1.is_empty() && nah == 0, || format!("{nah} Wegstücke der Besatzungen führen über die Bahn"));
    s.tick(&Eingabe { gefecht: true, ..NICHTS });
    let mut drauf = Vec::new();
    for _ in 0..(if c.quick { 20 } else { 75 }) {
        lauf(&mut s, 60, &NICHTS);
        if let Some(f) = s.gefecht.as_ref() {
            drauf.extend(f.panzer.iter().filter(|p| !p.bau.art.wartet() && p.flug.is_none() && p.bau.art != Art::LkwHx).filter(|p| { let o = p.lage(&s.sim).pos; rb::abstand(o.x, o.z) == 0.0 }).map(|p| p.bau.art.name()));
        }
    }
    c.check(drauf.is_empty() && r(&s).ausgeloest == 0, || format!("im Gefecht fahren über die Bahn: {drauf:?}, {} Minen gehen hoch", r(&s).ausgeloest));
    Ok(())
}

fn ohne(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let leopard = art("leopard")?;
    for feld in [rb::PFLUG, rb::SCHNUR] {
        for x in rb::SPUREN {
            let mut s = spiel(g, &[(leopard, x, feld[0] + 9.0)])?;
            einsteigen(&mut s, 0);
            let t0 = s.takt;
            while r(&s).ausgeloest == 0 && s.takt - t0 < 60 * 30 {
                s.tick(&Eingabe { vor: if p(&s).tempo(&s.sim) < 4.0 { 1.0 } else { 0.0 }, ..NICHTS });
            }
            let (da, q) = (lage(&s).pos.z, &p(&s).schaden);
            c.check(q.kette.iter().any(|k| *k > 0.0) && r(&s).ausgeloest > 0 && da > feld[1], || format!("ein Leopard fährt ungeräumt über das Feld bei x {x}, z {}: Ketten {:?}, {} Minen, bis z {da:.0}", feld[0], q.kette, r(&s).ausgeloest));
            // (his crew mends it after a while: until then he does not get on)
            lauf(&mut s, 60 * 5, &Eingabe { vor: 1.0, ..NICHTS });
            let (q, weit) = (&p(&s).schaden, da - lage(&s).pos.z);
            c.check(weit < 5.0 && q.kette.iter().any(|k| *k > 0.0), || format!("mit gerissener Kette fährt er in 5 s noch {weit:.1} m, Ketten {:?}", q.kette));
            c.check(!p(&s).zerstoert() && q.struktur < 0.999, || format!("eine Übungsmine: Struktur {:.2}", q.struktur));
        }
    }
    // ---- wheels
    let x = rb::SPUREN[0];
    let mut s = spiel(g, &[(art("wolf").or_else(|_| art("jeep")).unwrap_or(Art::Jeep), x, rb::PFLUG[0] + 6.0)])?;
    einsteigen(&mut s, 0);
    strecke(&mut s, [x, rb::PFLUG[0] + 6.0], [x, rb::PFLUG[1] - 4.0], 4.0);
    c.check(p(&s).schaden.reifen != 0 && r(&s).ausgeloest > 0, || format!("ein Geländewagen fährt ungeräumt durch: Reifen {:b}, {} Minen", p(&s).schaden.reifen, r(&s).ausgeloest));
    // ---- on foot, over one mine after the other
    let mut s = spiel(g, &[(leopard, 0.0, 800.0)])?;
    let orte: Vec<Vec3> = r(&s).minen.iter().take(12).map(|m| m.ort).collect();
    for o in orte {
        s.figur = physics::CharacterState::new(o + Vec3::new(0.0, 0.05, 0.3));
        lauf(&mut s, 40, &Eingabe { vor: 1.0, ..NICHTS });
    }
    c.check(r(&s).ausgeloest == 0 && s.modus == Modus::ZuFuss, || format!("ein Fußgänger löst {} Minen aus", r(&s).ausgeloest));
    Ok(())
}

/// a line fired and lying: the lane it showed before, the seconds it took to leave and to lie, the deepest it hung under the straight way
struct Schuss {
    soll: [Vec3; 2],
    los: f64,
    liegt: f64,
    haengt: f64,
    hoch: f64,
}

/// the key held until the rocket leaves, then until the line lies; what the player's tank does meanwhile is checked
fn feuern(c: &mut Ctx, s: &mut Spiel, n: &str) -> Result<Schuss, String> {
    let halten = Eingabe { schnur: true, vor: 1.0, ..NICHTS };
    let soll = vorschau(p(s), &s.sim).ok_or("keine Vorschau")?;
    let (z0, vorher) = (lage(s).pos.z, r(s).leinen.len());
    let w = p(s).bau.schnur[p(s).raeumt.an.or_else(|| (0..2).find(|&k| !p(s).raeumt.weg[k])).ok_or("keine Schnur mehr")?].clone();
    let mut los = 0.0;
    while r(s).leinen.len() == vorher {
        s.tick(&halten);
        los += DT;
        // (one after the other)
        let q = p(s);
        for f in w.folge.windows(2) {
            let (a, b) = (&q.bau.gelenke[f[0]], &q.bau.gelenke[f[1]]);
            c.check(q.gelenke[f[1]] == b.ruhe || q.gelenke[f[0]] == a.bis, || format!("{n}: {} bewegt sich vor {}", b.name, a.name));
        }
        if los > 30.0 {
            return Err(format!("nach {los:.0} s ist die Rakete nicht fort, der Werfer {:.0} % offen", 100.0 * q.schnur_bereit()));
        }
    }
    c.check((lage(s).pos.z - z0).abs() < 0.1, || format!("{n}: beim Aufrichten rollt er {:.2} m", lage(s).pos.z - z0));
    let (mut liegt, mut haengt, mut hoch) = (0.0, 0.0f64, f64::MIN);
    while r(s).leinen.last().is_some_and(|l| l.phase == Phase::Flug) {
        s.tick(&NICHTS);
        liegt += DT;
        if liegt > 30.0 {
            return Err(format!("nach {liegt:.0} s liegt die Schnur nicht, {} sind in der Luft", r(s).leinen.len()));
        }
        let l = r(s).leinen.last().ok_or("die Leine ist fort")?;
        hoch = hoch.max(l.punkte[0].y);
        // (how far its middle hangs under the straight way between its ends)
        let (a, b) = (l.punkte[0], *l.punkte.last().unwrap_or(&l.punkte[0]));
        for q in l.punkte.iter().filter(|_| !l.unten) {
            let d = b - a;
            let u = ((*q - a).dot(d) / d.dot(d).max(1e-9)).clamp(0.0, 1.0);
            haengt = haengt.max((a + d * u).y - q.y);
        }
    }
    Ok(Schuss { soll, los, liegt, haengt, hoch })
}

/// until the line has gone off
fn zuenden(s: &mut Spiel) -> f64 {
    let mut t = 0.0;
    while !r(s).leinen.is_empty() && t < 30.0 {
        s.tick(&NICHTS);
        t += DT;
    }
    t
}

fn schnur(c: &mut Ctx, g: &Arc<Gelaende>, n: &str, spur: usize) -> Result<(), String> {
    let x = rb::SPUREN[spur];
    let mut s = spiel(g, &[(art(n)?, x, rb::HALT + 12.0), (art("leopard")?, x, rb::PFLUG[0] + 14.0), (Art::LkwHx, x + 60.0, 760.0)])?;
    einsteigen(&mut s, 0);
    c.check(p(&s).raeumt() && p(&s).raeumt.da(&p(&s).bau) == 2, || format!("{n} trägt keine zwei Räumschnüre"));
    // ---- not while it drives: the key held from before it moves
    for _ in 0..60 * 2 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
    }
    s.tick(&Eingabe { vor: 1.0, schnur: true, ..NICHTS });
    c.check(p(&s).fahrt.abs() > 1.0 && p(&s).raeumt.an.is_none(), || format!("{n}: bei {:.1} m/s öffnet sich der Werfer", p(&s).fahrt));
    hin(&mut s, 0, x, rb::HALT);
    // ---- the key let go: all folds up again, no line is lost
    lauf(&mut s, 60, &Eingabe { schnur: true, ..NICHTS });
    let auf = p(&s).schnur_bereit();
    lauf(&mut s, 60 * 6, &NICHTS);
    c.check(auf > 0.05 && p(&s).schnur_bereit() == 0.0 && p(&s).raeumt.an.is_none() && p(&s).raeumt.da(&p(&s).bau) == 2 && r(&s).leinen.is_empty(), || format!("{n}: losgelassen bei {:.0} %, danach {:.0} %", 100.0 * auf, 100.0 * p(&s).schnur_bereit()));
    // ---- the first line
    let vorher: Vec<Vec3> = r(&s).minen.iter().map(|m| m.ort).collect();
    let weg = drin(&s, x, GASSE, rb::SCHNUR);
    let a = feuern(c, &mut s, n)?;
    let l = r(&s).leinen.last().ok_or("keine Leine")?.clone();
    let (i, k) = (Leine::ladung().next().unwrap_or(0), Leine::ladung().last().unwrap_or(0));
    let (nah, fern) = (l.punkte[i], l.punkte[k]);
    let neben = |a: Vec3, b: Vec3| sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z));
    c.note(&format!("{n}: die Rakete geht nach {:.1} s, steigt auf {:.1} m, die Schnur liegt {:.1} s später von z {:.1} bis {:.1} (gezeigt {:.1} bis {:.1}), hängt bis {:.1} m durch", a.los, a.hoch - rb::PLATZ_Y, a.liegt, nah.z, fern.z, a.soll[0].z, a.soll[1].z, a.haengt));
    c.check((nah.x - x).abs() < 0.4 && (fern.x - x).abs() < 0.4, || format!("{n}: die Schnur liegt nicht vor seiner Mitte: x {:.2} und {:.2} statt {x}", nah.x, fern.x));
    c.check(neben(nah, a.soll[0]) < 1.5 && neben(fern, a.soll[1]) < 1.5, || format!("{n}: die Schnur liegt {:.1} und {:.1} m neben der Vorschau", neben(nah, a.soll[0]), neben(fern, a.soll[1])));
    c.check(a.haengt > 1.0 && a.hoch - rb::PLATZ_Y > 8.0 && l.punkte.len() == PUNKTE, || format!("{n}: die Schnur hängt nur {:.2} m durch, {} Punkte, {:.1} m hoch", a.haengt, l.punkte.len(), a.hoch - rb::PLATZ_Y));
    c.check(a.liegt > FLUGZEIT && a.liegt < FLUGZEIT + 3.0, || format!("{n}: sie fliegt und fällt {:.1} s", a.liegt));
    let ueber = l.punkte.iter().skip(i.min(k)).take(LADUNG + 1).map(|q| (q.y - s.karte.as_ref().map_or(0.0, |k| k.hoehe(q.x, q.z)) - 0.05).abs()).fold(0.0, f64::max);
    c.check(ueber < 0.06, || format!("{n}: die Ladung schwebt {ueber:.2} m über dem Boden"));
    c.check(nah.z > rb::SCHNUR[0] && nah.z < rb::SCHNUR[0] + 5.0 && fern.z < rb::SCHNUR[1] && fern.z > rb::SCHNUR[1] - 8.0, || format!("{n}: von der Haltelinie aus reicht sie nicht über das Feld: z {:.1} bis {:.1}", nah.z, fern.z));
    let t = zuenden(&mut s);
    c.check((t - WARNUNG - LADUNG as f64 / 60.0).abs() < 0.3, || format!("{n}: sie zündet nach {t:.1} s"));
    let uebrig = drin(&s, x, GASSE - 0.3, rb::SCHNUR);
    c.check(uebrig == 0 && weg > 8, || format!("{n}: in der Gasse liegen noch {uebrig} von {weg} Minen"));
    // (beside it they are all there: only those near the line are gone)
    let m = r(&s).minen.clone();
    let zu_weit = m.iter().zip(&vorher).filter(|(m, o)| m.weg && (o.x - x).abs() > GASSE + 0.8).count();
    c.check(zu_weit == 0 && r(&s).ausgeloest == 0 && drin(&s, x, 14.0, rb::SCHNUR) > 25, || format!("{n}: {zu_weit} Minen neben der Gasse sind fort, {} übrig", drin(&s, x, 14.0, rb::SCHNUR)));
    let k = s.karte.as_ref().ok_or("keine Karte")?;
    let tief = (0..40).map(|i| rb::PLATZ_Y - k.hoehe(x, rb::SCHNUR[0] - 8.0 - i as f64)).fold(0.0, f64::max);
    c.check(tief > 0.08 && tief < 0.4, || format!("{n}: die Gasse ist {tief:.2} m tief"));
    c.check(heil(&s, 0), || format!("{n}: sein eigener Schuss beschädigt ihn: {:?}", p(&s).schaden));
    // ---- the Leopard through it
    hin(&mut s, 0, x, rb::PFLUG[0] + 30.0);
    hin(&mut s, 1, x, rb::SCHNUR[0] + 9.0);
    einsteigen(&mut s, 1);
    strecke(&mut s, [x, rb::SCHNUR[0] + 9.0], [x, rb::SCHNUR[1] - 7.0], 4.0);
    c.check(heil(&s, 1) && r(&s).ausgeloest == 0 && lage(&s).pos.z < rb::SCHNUR[1] - 5.0, || format!("{n}: ein Leopard in der geräumten Gasse: {:?}, {} Minen, bei z {:.0}", p(&s).schaden, r(&s).ausgeloest, lage(&s).pos.z));
    // ---- the second one, no third
    hin(&mut s, 1, x + 60.0, 700.0);
    einsteigen(&mut s, 0);
    feuern(c, &mut s, n)?;
    // (he is not there any more: the rope stays behind on the ground, nothing of it hangs in the air)
    hin(&mut s, 0, x + 40.0, rb::PFLUG[0] + 30.0);
    lauf(&mut s, 60 * 2, &NICHTS);
    let l = r(&s).leinen.last().ok_or("keine Leine")?;
    let ueber = l.punkte.iter().skip(1).map(|q| q.y - s.karte.as_ref().map_or(0.0, |k| k.hoehe(q.x, q.z))).fold(0.0, f64::max);
    let weit = l.punkte.windows(2).map(|w| (w[1] - w[0]).length()).fold(0.0, f64::max);
    c.check(ueber < 0.12 && weit < 5.0, || format!("{n}: er ist fort, das Seil hängt {ueber:.2} m über dem Boden, ein Stück ist {weit:.1} m lang"));
    zuenden(&mut s);
    lauf(&mut s, 60 * 8, &NICHTS);
    lauf(&mut s, 60 * 8, &Eingabe { schnur: true, ..NICHTS });
    c.check(p(&s).raeumt.da(&p(&s).bau) == 0 && r(&s).leinen.is_empty() && p(&s).raeumt.an.is_none() && vorschau(p(&s), &s.sim).is_none(), || format!("{n}: eine dritte Schnur"));
    let q = p(&s);
    c.check(q.bau.schnur.iter().all(|w| w.leine.iter().chain([&w.rakete]).all(|&k| q.bau.schnur_fort(k, q.gelenke[k]))), || format!("{n}: eine verschossene Schnur ist noch zu sehen"));
    // ---- beside the lorry
    let l = s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[2].lage(&s.sim).pos);
    hin(&mut s, 0, l.x + 5.0, l.z);
    lauf(&mut s, 60 * (NACHLADEN as u32 + 2), &NICHTS);
    let eine = p(&s).raeumt.da(&p(&s).bau);
    lauf(&mut s, 60 * (NACHLADEN as u32 + 2), &NICHTS);
    c.check(eine == 1 && p(&s).raeumt.da(&p(&s).bau) == 2, || format!("{n}: am Lkw nach {} s {eine}, danach {} Schnüre", NACHLADEN + 2, p(&s).raeumt.da(&p(&s).bau)));
    Ok(())
}

fn nah(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let x = rb::SPUREN[1];
    let mut s = spiel(g, &[(art("m1150_abv")?, x, rb::HALT), (art("leopard")?, x + 60.0, 700.0), (Art::Jeep, x + 66.0, 700.0), (Art::Jeep, x + 72.0, 700.0)])?;
    einsteigen(&mut s, 0);
    feuern(c, &mut s, "m1150_abv")?;
    // (into the lane between its lying and its going off: over the line, beside it, twenty metres off)
    crate::t_anhaenger::hinsetzen(&mut s, 1, Vec3::new(x, rb::PLATZ_Y + 0.06, 640.0), 0.0);
    crate::t_anhaenger::hinsetzen(&mut s, 2, Vec3::new(x + 3.4, rb::PLATZ_Y + 0.06, 625.0), 0.0);
    crate::t_anhaenger::hinsetzen(&mut s, 3, Vec3::new(x + 22.0, rb::PLATZ_Y + 0.06, 625.0), 0.0);
    zuenden(&mut s);
    let schaden = |k: usize| s.gefecht.as_ref().map(|g| g.panzer[k].schaden.clone()).ok_or("kein Gefecht");
    let (a, b, d) = (schaden(1)?, schaden(2)?, schaden(3)?);
    c.check(a.kette.iter().any(|k| *k > 0.0) && a.ende.is_none(), || format!("ein Leopard auf der Schnur: Ketten {:?}, Struktur {:.2}", a.kette, a.struktur));
    c.check(b.struktur < 0.8 || b.reifen != 0, || format!("ein Geländewagen daneben: {b:?}"));
    c.check(d.struktur > 0.999 && d.reifen == 0, || format!("ein Geländewagen 22 m weiter: {d:?}"));
    c.note(&format!("auf der Schnur: Leopard Struktur {:.2}; 3 m daneben: Geländewagen {:.2}; 22 m: {:.2}", a.struktur, b.struktur, d.struktur));
    Ok(())
}

/// the plough down or up: at the working place, its joint to one end
fn schild(s: &mut Spiel, wert: f64) {
    let Some(k) = p(s).bau.gelenke.iter().position(|g| g.name == "schild") else { return };
    s.tick(&Eingabe { arbeit: true, waffe: Some(0), ..NICHTS });
    for _ in 0..60 * 12 {
        let ab = wert - p(s).gelenke[k];
        if ab.abs() < 1e-6 {
            break;
        }
        s.tick(&Eingabe { vor: ab.signum(), ..NICHTS });
    }
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
}

fn pflug(c: &mut Ctx, g: &Arc<Gelaende>, n: &str, spur: usize) -> Result<(), String> {
    let x = rb::SPUREN[spur];
    let feld = rb::PFLUG;
    let (von, bis) = ([x, feld[0] + 12.0], [x, feld[1] - 14.0]);
    let bis_wert = |s: &Spiel| p(s).bau.gelenke.iter().find(|g| g.name == "schild").map_or(0.0, |g| g.bis);
    // ---- with the plough up: it is a tank like the others
    let mut s = spiel(g, &[(art(n)?, von[0], von[1]), (art("leopard")?, x + 60.0, 760.0)])?;
    einsteigen(&mut s, 0);
    strecke(&mut s, von, bis, 3.0);
    c.check(p(&s).schaden.kette.iter().any(|k| *k > 0.0), || format!("{n}: mit gehobenem Pflug kommt er heil durch das Minenfeld"));
    // ---- down, the throttle open from the start: the hull rises, the plough stays in the ground
    let mut s = spiel(g, &[(art(n)?, x, feld[0] + 24.0)])?;
    einsteigen(&mut s, 0);
    let ganz = bis_wert(&s);
    schild(&mut s, ganz);
    // (its speed over the ground, second by second: `fahrt` is that of its tracks)
    let (mut schnell, mut takte, mut dort) = (0.0f64, 0, lage(&s).pos.z);
    while lage(&s).pos.z > feld[1] - 12.0 && takte < 60 * 60 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        takte += 1;
        if takte % 60 == 0 {
            schnell = schnell.max(dort - lage(&s).pos.z);
            dort = lage(&s).pos.z;
        }
    }
    let k = s.karte.as_ref().ok_or("keine Karte")?;
    let flach = (0..32).map(|i| k.hoehe(x, feld[0] - 6.0 - i as f64) - rb::PLATZ_Y).fold(f64::MIN, f64::max);
    c.check(heil(&s, 0) && r(&s).ausgeloest == 0 && lage(&s).pos.z < feld[1] - 10.0, || format!("{n}: mit Vollgas gepflügt: {:?}, {} Minen gehen hoch, er kommt bis z {:.0}", p(&s).schaden, r(&s).ausgeloest, lage(&s).pos.z));
    c.check(flach < -0.08 && schnell > 2.5 && schnell < 5.0, || format!("{n}: mit Vollgas ist die Furche stellenweise nur {flach:.2} m tief, er fährt bis {schnell:.1} m/s"));
    c.note(&format!("{n}: mit Vollgas {schnell:.1} m/s, die Furche überall unter {flach:.2} m"));
    // ---- slowly
    let mut s = spiel(g, &[(art(n)?, von[0], von[1]), (art("leopard")?, x + 60.0, 760.0)])?;
    einsteigen(&mut s, 0);
    let vorher = drin(&s, x, 14.0, feld);
    let gasse = drin(&s, x, 1.95, feld);
    let unten = bis_wert(&s);
    schild(&mut s, unten);
    let t0 = s.takt;
    strecke(&mut s, von, bis, 3.0);
    let dauer = (s.takt - t0) as f64 * DT;
    c.check(heil(&s, 0) && r(&s).ausgeloest == 0, || format!("{n}: beim Pflügen {:?}, {} Minen gehen hoch", p(&s).schaden, r(&s).ausgeloest));
    c.check(lage(&s).pos.z < feld[1] - 12.0, || format!("{n}: er kommt mit dem Pflug nur bis z {:.0}", lage(&s).pos.z));
    let (jetzt, noch) = (r(&s).minen.iter().filter(|m| !m.weg && m.ort.z > feld[1] - 12.0).count(), drin(&s, x, 1.95, [feld[0], feld[1]]));
    c.check(gasse > 8 && noch == 0 && jetzt >= vorher && r(&s).minen.iter().all(|m| !m.weg), || format!("{n}: in der Spur lagen {gasse} Minen, nach dem Pflug {noch}; {} von {vorher} noch da", jetzt.min(vorher)));
    let am_rand = r(&s).minen.iter().filter(|m| m.neigt > 0.0).map(|m| abstand(m, Vec3::new(x, 0.0, feld[0]), Vec3::new(x, 0.0, feld[1])));
    let (lo, hi) = am_rand.clone().fold((f64::MAX, 0.0f64), |a, d| (a.0.min(d), a.1.max(d)));
    c.check(am_rand.count() >= gasse && lo > 2.0 - MINE_R && hi < 4.5, || format!("{n}: die geschobenen Minen liegen {lo:.1} bis {hi:.1} m neben der Mitte"));
    // ---- the furrow and its banks
    let k = s.karte.as_ref().ok_or("keine Karte")?;
    let schnitt = |q: f64| (0..30).map(|i| k.hoehe(x + q, feld[0] - 6.0 - i as f64) - rb::PLATZ_Y).sum::<f64>() / 30.0;
    let (mitte, links, rechts) = (schnitt(0.0), schnitt(-2.8), schnitt(2.8));
    // (an even bank, no row of heaps: its crest from metre to metre)
    let kamm = |i: i32| [-1.0, 1.0].map(|s| (24..42).map(|q| k.hoehe(x + s * 0.1 * q as f64, feld[0] - 6.0 - i as f64) - rb::PLATZ_Y).fold(f64::MIN, f64::max));
    let (lo_k, hi_k) = (0..30).flat_map(kamm).fold((f64::MAX, f64::MIN), |a, h| (a.0.min(h), a.1.max(h)));
    let sprung = (0..28).flat_map(|i| [0, 1].map(|s| (kamm(i)[s] - kamm(i + 2)[s]).abs())).fold(0.0, f64::max);
    c.check(lo_k > 0.12 && hi_k < 0.65 && sprung < 0.12, || format!("{n}: der Kamm der Wälle ist {lo_k:.2} bis {hi_k:.2} m hoch, auf zwei Metern bis {sprung:.2} m auf oder ab"));
    // (the mines at the side lie on it, none under it)
    let unter = r(&s).minen.iter().filter(|m| m.neigt > 0.0 && (m.ort.y - k.hoehe(m.ort.x, m.ort.z)).abs() > 0.03).count();
    c.check(unter == 0, || format!("{n}: {unter} geschobene Minen liegen nicht auf dem Boden"));
    c.check(mitte < -0.10 && mitte > -0.40 && links > 0.04 && rechts > 0.04, || format!("{n}: die Furche ist {mitte:.2} m tief, die Wälle {links:.2} und {rechts:.2} m hoch"));
    c.note(&format!("{n}: pflügt {:.0} m in {dauer:.0} s; Furche {mitte:.2} m, Wälle {links:.2} und {rechts:.2} m, ihr Kamm {lo_k:.2} bis {hi_k:.2} m, auf 2 m {sprung:.2}; {} Minen {lo:.1} bis {hi:.1} m neben der Mitte", von[1] - bis[1], r(&s).minen.iter().filter(|m| m.neigt > 0.0).count()));
    // ---- the Leopard behind it
    hin(&mut s, 0, x + 60.0, 730.0);
    hin(&mut s, 1, von[0], von[1]);
    einsteigen(&mut s, 1);
    strecke(&mut s, von, bis, 3.5);
    c.check(heil(&s, 1) && r(&s).ausgeloest == 0 && lage(&s).pos.z < feld[1] - 12.0, || format!("{n}: ein Leopard in der Furche: {:?}, {} Minen, bei z {:.0}", p(&s).schaden, r(&s).ausgeloest, lage(&s).pos.z));
    // ---- all as it was
    s.tick(&Eingabe { zuruecksetzen: true, ..NICHTS });
    lauf(&mut s, 30, &NICHTS);
    let k = s.karte.as_ref().ok_or("keine Karte")?;
    let rest = (0..60).map(|i| (k.hoehe(x, feld[0] - i as f64) - rb::PLATZ_Y).abs().max((k.hoehe(x + 2.8, feld[0] - i as f64) - rb::PLATZ_Y).abs())).fold(0.0, f64::max);
    c.check(rest < 0.03 && drin(&s, x, 14.0, feld) == vorher && drin(&s, x, 1.95, feld) == gasse, || format!("{n}: nach R ist die Bahn bis {rest:.2} m uneben, {} von {vorher} Minen liegen da", drin(&s, x, 14.0, feld)));
    Ok(())
}
