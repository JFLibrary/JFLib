// t_leben -- (wave 5) the group leben: the traffic, the tram and the people together, as the window runs them (each part has a
// group of its own with the others made up: verkehr, passanten)
//
//   Three places (the market, the Bahnhofstraße, the Hohe Straße with its bend), morning and evening, five minutes each (--quick:
//   one; --ganz: twenty), the whole town alive around a figure that stands there.  Every tick: nobody who walks about is in the
//   rectangle of a vehicle or of the tram (a person steps on at a stop: those count only outside its sides); no vehicle waits for
//   minutes; the tram goes on.  What a tick of the life costs is a note.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::passanten::{Phase, Tun};
use game2_core::spiel::{Eingabe, Spiel};
use game2_core::umfeld::{Art, Hindernis};
use physics::{CharacterState, Vec3};

use crate::Ctx;

/// where the figure stands: name, place (a pavement, the square)
const ORTE: [(&str, [f64; 3]); 3] = [("Markt", [-252.0, -0.15, -21.0]), ("Bahnhofstraße", [-560.0, 0.0, 14.2]), ("Hohe Straße", [-415.0, 0.0, 8.0])];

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

fn platz(c: &mut Ctx, name: &str, ort: Vec3, abend: bool, minuten: u32) -> Result<(), String> {
    let mut s = neu(ort, abend)?;
    let n = minuten * 3600;
    let (mut beruehrt, mut erste): (u32, Option<String>) = (0, None);
    let (mut naechst, mut leute_max, mut fahrzeuge, mut nah_summe) = (f64::INFINITY, 0usize, 0u64, 0u64);
    let (mut zeit, mut schlimmste) = (0u64, 0u64);
    let mut wagen: Vec<Hindernis> = Vec::new();
    let mut bahn_weg = 0.0;
    let mut steht: Vec<String> = Vec::new();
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
        // (who stands for a minute: what stands before it, for the report)
        if steht.len() < 4 {
            for w in l.verkehr.wagen.iter().filter(|w| w.gewartet == 60 * 60) {
                let o = w.ort();
                let mut vor: Vec<(f64, String)> = wagen.iter().filter(|h| h.nr != w.nr || h.art != Art::Verkehr).map(|h| (h.abstand(o), format!("{:?} {} bei {:.1}, {:.1} mit {:.1}", h.art, h.nr, h.ort.x, h.ort.z, h.tempo.length()))).collect();
                vor.extend(l.passanten.leute.iter().enumerate().filter(|(_, m)| m.nah && (m.ort - o).length() < 14.0).map(|(i, m)| ((m.ort - o).length(), format!("Mensch {i} {:?} bei {:.1}, {:.1}, wartet {}", m.tun, m.ort.x, m.ort.z, m.wartet))));
                vor.sort_by(|a, b| a.0.total_cmp(&b.0));
                vor.truncate(9);
                steht.push(format!("Takt {t}: {:?} {} bei {:.1}, {:.1}; davor {}", w.sorte, w.nr, o.x, o.z, vor.iter().map(|v| format!("[{:.1} m {}]", v.0, v.1)).collect::<Vec<_>>().join(" ")));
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
        "{name}, {minuten} min: {:.0} Leute um die Figur (höchstens {leute_max}), {:.1} Fahrzeuge; am nächsten an einem Wagen {naechst:.2} m; längstes Warten {warten:.0} s; die Bahn fuhr {bahn_weg:.0} m; ein Takt {:.2} ms, der längste {:.1}",
        nah_summe as f64 / (n - 120) as f64,
        fahrzeuge as f64 / (n - 120) as f64,
        zeit as f64 / n as f64 / 1000.0,
        schlimmste as f64 / 1000.0
    ));
    c.check(beruehrt == 0, || format!("{name}: {beruehrt} mal jemand in einem Wagen, zuerst {}", erste.unwrap_or_default()));
    c.check(warten < 150.0, || format!("{name}: ein Fahrzeug wartete {warten:.0} s; {}", steht.join("\n    ")));
    c.check(bahn_weg > 60.0 * minuten as f64, || format!("{name}: die Bahn fuhr in {minuten} min nur {bahn_weg:.0} m"));
    Ok(())
}
