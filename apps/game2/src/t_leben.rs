// t_leben -- (wave 5) the group leben: the traffic, the tram and the people together, as the window runs them (each part has a
// group of its own with the others made up: verkehr, passanten)
//
//   Four places (the market, the Bahnhofstraße, the Hohe Straße with its bend, the Brückenstraße by the gate), morning and evening,
//   five minutes each (--quick: one; --ganz: twenty), the whole town alive around a figure that stands there.  Every tick: nobody who
//   walks about is in the rectangle of a vehicle or of the tram (a person steps on at a stop: those count only outside its sides); no
//   vehicle and nobody on foot waits for minutes; the tram goes on.  What a tick of the life costs is a note.
//
//   Then a tram the player left standing right before a cart that crosses the rails: neither could go on by itself.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bahn::{Fahrer, Phase as Bahnphase};
use game2_core::netz::Stueck;
use game2_core::passanten::{Phase, Tun};
use game2_core::spiel::{Eingabe, Spiel};
use game2_core::umfeld::{Art, Hindernis};
use physics::{CharacterState, Vec3};

use crate::Ctx;

/// where the figure stands: name, place (a pavement, the square)
const ORTE: [(&str, [f64; 3]); 4] = [("Markt", [-252.0, -0.15, -21.0]), ("Bahnhofstraße", [-560.0, 0.0, 14.2]), ("Hohe Straße", [-415.0, 0.0, 8.0]), ("Brückenstraße am Tor", [-62.0, 0.0, -38.0])];

fn neu(ort: Vec3, abend: bool) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    // (a ground of its own where the replica of the market has none)
    game2_core::welt::kiste(&mut s.sim, ort + Vec3::new(-3.0, -1.0, -3.0), ort + Vec3::new(3.0, 0.0, 3.0));
    s.figur = CharacterState::new(ort + Vec3::new(0.0, 0.02, 0.0));
    s.beleben();
    let l = s.leben.as_mut().ok_or("beleben tut nichts")?;
    l.verkehr.tageszeit(abend);
    l.passanten.phase = if abend { Phase::Abend } else { Phase::Morgen };
    Ok(s)
}

pub fn run(c: &mut Ctx) {
    if let Err(e) = bahn_im_weg(c) {
        c.check(false, || e);
    }
    let minuten = if c.quick { 1 } else if crate::flag("--ganz") { 20 } else { 5 };
    for (name, o) in ORTE {
        for abend in [false, true] {
            let wann = if abend { "abends" } else { "morgens" };
            if let Err(e) = platz(c, &format!("{name} {wann}"), Vec3::new(o[0], o[1], o[2]), abend, minuten) {
                c.check(false, || e);
            }
        }
    }
}

/// the tram stands with its nose at the side of a vehicle that has begun to cross the rails (the player drove it there and got off):
/// neither can go on; the vehicle goes back off the rails, the tram drives, the vehicle follows
fn bahn_im_weg(c: &mut Ctx) -> Result<(), String> {
    let mut s = neu(Vec3::new(ORTE[0].1[0], ORTE[0].1[1], ORTE[0].1[2]), false)?;
    let mut steht: Option<(u32, u32, f64, f64)> = None;
    for t in 0..10 * 3600 {
        s.tick(&Eingabe::default());
        let l = s.leben.as_mut().ok_or("das Leben ist weg")?;
        let Some((seit, nr, weg, bahn_s)) = steht else {
            let n = l.verkehr.netz.clone();
            for f in &l.verkehr.wagen {
                let Stueck::Weg(wi) = f.route[f.i] else { continue };
                let vorn = f.s + f.sorte.werte().vorn;
                if n.wege[wi as usize].gleis.iter().any(|g| vorn > g[0] + 0.7 && vorn < g[0] + 1.2) {
                    let q = l.bahn.linie.weg.naechster(f.punkt(&n, f.sorte.werte().vorn));
                    steht = Some((t, f.nr, f.weg, q.s));
                    let r = l.bahn.richtung as f64;
                    l.bahn.s = q.s - r * (l.bahn.masse.puffer + 0.3);
                    (l.bahn.s_vor, l.bahn.v, l.bahn.a) = (l.bahn.s, 0.0, 0.0);
                    l.bahn.setze_fahrer(Fahrer::Fahrplan);
                    break;
                }
            }
            continue;
        };
        let f = l.verkehr.wagen.iter().find(|f| f.nr == nr);
        let weit = (l.bahn.s - bahn_s).abs();
        if f.is_none_or(|f| f.weg > weg + 25.0) && weit > 20.0 {
            c.note(&format!("die Bahn vor einem Wagen auf den Schienen: nach {} s sind beide weiter", (t - seit) / 60));
            return Ok(());
        }
        if t - seit > 90 * 60 {
            let k = l.verkehr.wagen.iter().position(|f| f.nr == nr);
            let warum = k.map_or(String::new(), |k| l.verkehr.steht_weil(k, &l.sammlung.hindernisse));
            return Err(format!("die Bahn vor einem Wagen auf den Schienen: nach 90 s steht noch einer; {warum}; {}", l.bahn.steht_weil(&l.sammlung.hindernisse, &l.sammlung.absichten)));
        }
    }
    Err(String::from("in zehn Minuten fuhr niemand über die Schienen"))
}

fn platz(c: &mut Ctx, name: &str, ort: Vec3, abend: bool, minuten: u32) -> Result<(), String> {
    let mut s = neu(ort, abend)?;
    let n = minuten * 3600;
    let (mut beruehrt, mut erste): (u32, Option<String>) = (0, None);
    let (mut naechst, mut leute_max, mut fahrzeuge, mut nah_summe) = (f64::INFINITY, 0usize, 0u64, 0u64);
    let (mut zeit, mut schlimmste) = (0u64, 0u64);
    let mut wagen: Vec<Hindernis> = Vec::new();
    let mut bahn_weg = 0.0;
    let mut steht: Vec<String> = Vec::new();
    let mut leute_warten = 0u32;
    let (mut bahn_steht, mut bahn_max) = (0u32, 0u32);
    let mut bahn_vor: Option<Vec3> = None;
    for t in 0..n {
        let t0 = plat::time_us();
        s.tick(&Eingabe::default());
        let d = plat::time_us() - t0;
        zeit += d;
        schlimmste = schlimmste.max(d);
        let l = s.leben.as_ref().ok_or("das Leben ist weg")?;
        wagen.clear();
        wagen.extend(l.sammlung.hindernisse.iter().copied().filter(|h| matches!(h.art, Art::Verkehr | Art::Bahn)));
        if let Some(b) = wagen.iter().find(|h| h.art == Art::Bahn) {
            if let Some(v) = bahn_vor {
                bahn_weg += (b.ort - v).length();
            }
            bahn_vor = Some(b.ort);
        }
        bahn_steht = if l.bahn.v < 0.02 && l.bahn.phase == Bahnphase::Fahrt { bahn_steht + 1 } else { 0 };
        if bahn_steht > bahn_max {
            bahn_max = bahn_steht;
            if bahn_steht == 60 * 60 {
                steht.push(format!("Takt {t}: {}", l.bahn.steht_weil(&l.sammlung.hindernisse, &l.sammlung.absichten)));
            }
        }
        // (who stands for a minute: what for, and the people around it, for the report)
        if steht.len() < 4 {
            for (k, w) in l.verkehr.wagen.iter().enumerate().filter(|(_, w)| w.gewartet == 60 * 60) {
                let o = w.ort();
                let mut leute: Vec<(f64, usize)> = l.passanten.leute.iter().enumerate().filter(|(_, m)| m.nah).map(|(i, m)| ((m.ort - o).length(), i)).filter(|x| x.0 < 5.0).collect();
                leute.sort_by(|a, b| a.0.total_cmp(&b.0));
                leute.truncate(4);
                steht.push(format!("Takt {t}: {:?} {} bei {:.1}, {:.1}: {}; bei ihm {}", w.sorte, w.nr, o.x, o.z, l.verkehr.steht_weil(k, &l.sammlung.hindernisse), leute.iter().map(|x| format!("[{}]", l.passanten.steht_weil(x.1, &l.sammlung.absichten))).collect::<Vec<_>>().join(" ")));
            }
        }
        // (the first two seconds: everybody is set down somewhere)
        if t < 120 {
            continue;
        }
        fahrzeuge += wagen.iter().filter(|h| h.art == Art::Verkehr && (h.ort - ort).length() < 90.0).count() as u64;
        let mut nah = 0;
        for (i, m) in l.passanten.leute.iter().enumerate() {
            if !m.nah || matches!(m.tun, Tun::Drin { .. } | Tun::Heraus { .. } | Tun::Hinein { .. }) {
                continue;
            }
            nah += 1;
            if m.wartet as u32 > leute_warten {
                leute_warten = m.wartet as u32;
                if m.wartet == 60 * 90 {
                    steht.push(format!("Takt {t}: {}", l.passanten.steht_weil(i, &l.sammlung.absichten)));
                }
            }
            for h in &wagen {
                if (h.ort - m.ort).length() > 12.0 {
                    continue;
                }
                let a = h.abstand(m.ort);
                naechst = naechst.min(a);
                if a <= 0.0 {
                    beruehrt += 1;
                    if erste.is_none() {
                        erste = Some(format!("Takt {t}: {i} ({:?}) bei {:.1}, {:.1} in {:?} {} bei {:.1}, {:.1} mit {:.1} m/s", m.tun, m.ort.x, m.ort.z, h.art, h.nr, h.ort.x, h.ort.z, h.tempo.length()));
                    }
                }
            }
        }
        leute_max = leute_max.max(nah);
        nah_summe += nah as u64;
    }
    let l = s.leben.as_ref().ok_or("das Leben ist weg")?;
    let warten = l.verkehr.laengstes_warten as f64 / 60.0;
    c.note(&format!(
        "{name}, {minuten} min: {:.0} Leute um die Figur (höchstens {leute_max}), {:.1} Fahrzeuge; am nächsten an einem Wagen {naechst:.2} m; längstes Warten {warten:.0} s, zu Fuß {:.0}, die Bahn unterwegs {:.0}; sie fuhr {bahn_weg:.0} m; ein Takt {:.2} ms, der längste {:.1}",
        nah_summe as f64 / (n - 120) as f64,
        fahrzeuge as f64 / (n - 120) as f64,
        leute_warten as f64 / 60.0,
        bahn_max as f64 / 60.0,
        zeit as f64 / n as f64 / 1000.0,
        schlimmste as f64 / 1000.0
    ));
    c.check(beruehrt == 0, || format!("{name}: {beruehrt} mal jemand in einem Wagen, zuerst {}", erste.unwrap_or_default()));
    c.check(warten < 150.0, || format!("{name}: ein Fahrzeug wartete {warten:.0} s; {}", steht.join("\n    ")));
    c.check(leute_warten < 60 * 150, || format!("{name}: jemand wartete {:.0} s; {}", leute_warten as f64 / 60.0, steht.join("\n    ")));
    c.check(bahn_max < 60 * 90, || format!("{name}: die Bahn stand {:.0} s auf der Strecke; {}", bahn_max as f64 / 60.0, steht.join("\n    ")));
    c.check(bahn_weg > 60.0 * minuten as f64, || format!("{name}: die Bahn fuhr in {minuten} min nur {bahn_weg:.0} m"));
    Ok(())
}
