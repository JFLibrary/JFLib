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

/// `ort` over the flat plan
fn neu(ort: Vec3, abend: bool) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    let ort = s.orte.gelaende.welt(ort);
    // (a ground of its own where the replica of the market has none)
    game2_core::welt::kiste(&mut s.sim, ort + Vec3::new(-3.0, -1.0, -3.0), ort + Vec3::new(3.0, 0.0, 3.0));
    s.figur = CharacterState::new(ort + Vec3::new(0.0, 0.02, 0.0));
    s.beleben_mit(crate::bild_leute::zahlen());
    let l = s.leben.as_mut().ok_or("beleben tut nichts")?;
    l.verkehr.tageszeit(abend);
    l.passanten.phase = if abend { Phase::Abend } else { Phase::Morgen };
    Ok(s)
}

pub fn run(c: &mut Ctx) {
    // ((g2fix) what the player sees of the traffic: `--test leben --zaehlen`, nothing else)
    if crate::flag("--zaehlen") {
        let minuten = crate::arg("--minuten").and_then(|m| m.parse().ok()).unwrap_or(5);
        for (name, o) in ORTE {
            for abend in [false, true] {
                if let Err(e) = zaehlen(c, name, Vec3::new(o[0], o[1], o[2]), abend, minuten) {
                    c.check(false, || e);
                }
            }
        }
        return;
    }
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
    // ((g2fix) the people as the window draws them, the tick before: nobody may leap between two ticks, near or far)
    let mut gezeigt: Option<crate::bild_leute::Stand> = None;
    let (mut spruenge, mut weitester, mut erster_sprung): (u32, f64, Option<String>) = (0, 0.0, None);
    for t in 0..n {
        let t0 = plat::time_us();
        s.tick(&Eingabe::default());
        let d = plat::time_us() - t0;
        zeit += d;
        schlimmste = schlimmste.max(d);
        let st = crate::bild_leute::Stand::von(&s);
        // (the first two seconds: who begins along its way far from the game's start is put there, a few each tick)
        if let Some(alt) = gezeigt.as_ref().filter(|_| t > 120) {
            let mut i = 0;
            for e in &st.leute {
                while i < alt.leute.len() && alt.leute[i].nr < e.nr {
                    i += 1;
                }
                let Some(a) = alt.leute.get(i).filter(|a| a.nr == e.nr) else { continue };
                let (dx, dz) = (e.ort.x - a.ort.x, e.ort.z - a.ort.z);
                let w = physics::math::sqrt(dx * dx + dz * dz);
                weitester = weitester.max(w);
                // (a push, a flight from a car: 0.14 m at most; up the steps of a door 0.26 m; before 18 Dec a far one went from its
                // way to its place, from the door to its way in one tick, metres)
                if w > 0.3 {
                    spruenge += 1;
                    if erster_sprung.is_none() {
                        let m = &s.leben.as_ref().ok_or("das Leben ist weg")?.passanten.leute[e.nr as usize];
                        erster_sprung = Some(format!("Takt {t}: {} {w:.2} m bei {:.1}, {:.1} ({:?}, nah {}), {:.0} m von der Figur", e.nr, e.ort.x, e.ort.z, m.tun, m.nah, (e.ort - ort).length()));
                    }
                }
            }
        }
        gezeigt = Some(st);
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
    c.note(&format!("{name}: wie das Fenster sie zeigt, kam niemand in einem Takt weiter als {:.2} m", weitester));
    c.check(spruenge == 0, || format!("{name}: {spruenge} mal sprang jemand im Bild, zuerst {}", erster_sprung.unwrap_or_default()));
    c.check(beruehrt == 0, || format!("{name}: {beruehrt} mal jemand in einem Wagen, zuerst {}", erste.unwrap_or_default()));
    c.check(warten < 150.0, || format!("{name}: ein Fahrzeug wartete {warten:.0} s; {}", steht.join("\n    ")));
    c.check(leute_warten < 60 * 150, || format!("{name}: jemand wartete {:.0} s; {}", leute_warten as f64 / 60.0, steht.join("\n    ")));
    c.check(bahn_max < 60 * 90, || format!("{name}: die Bahn stand {:.0} s auf der Strecke; {}", bahn_max as f64 / 60.0, steht.join("\n    ")));
    c.check(bahn_weg > 60.0 * minuten as f64, || format!("{name}: die Bahn fuhr in {minuten} min nur {bahn_weg:.0} m"));
    Ok(())
}

/// ((g2fix) `--zaehlen`) what the player sees of the traffic and the people at one place: per tick the vehicles within 30, 60 and
/// 100 m of the figure (and of them those that drive), the different ones that came within 60 m, how many stand in the whole town and
/// why (once a second, for those that have stood a second or more: from Verkehr::steht_weil's words), the people around
fn zaehlen(c: &mut Ctx, name: &str, ort: Vec3, abend: bool, minuten: u32) -> Result<(), String> {
    let mut s = neu(ort, abend)?;
    let n = minuten * 3600;
    let mut band = [0u64; 3];
    let mut faehrt = [0u64; 3];
    let mut gesehen: Vec<u32> = Vec::new();
    let (mut alle, mut alle_fahren, mut proben) = (0u64, 0u64, 0u64);
    // (why they stand: people, a junction, the one ahead, the tram, another vehicle in the way, something else)
    let mut warum = [0u64; 6];
    let (mut leute_nah, mut leute_30, mut zeit) = (0u64, 0u64, 0u64);
    let mut sorten = [0u64; 4];
    for t in 0..n {
        let t0 = plat::time_us();
        s.tick(&Eingabe::default());
        zeit += plat::time_us() - t0;
        if t < 120 {
            continue;
        }
        let l = s.leben.as_ref().ok_or("das Leben ist weg")?;
        for f in &l.verkehr.wagen {
            let o = f.ort();
            let (dx, dz) = (o.x - ort.x, o.z - ort.z);
            let d = physics::math::sqrt(dx * dx + dz * dz);
            for (k, r) in [30.0, 60.0, 100.0].into_iter().enumerate() {
                if d < r {
                    band[k] += 1;
                    faehrt[k] += (f.v > 0.3) as u64;
                }
            }
            if d < 60.0 && !gesehen.contains(&f.nr) {
                gesehen.push(f.nr);
            }
            if d < 100.0 {
                sorten[game2_core::verkehr::Sorte::ALLE.iter().position(|x| *x == f.sorte).unwrap_or(0)] += 1;
            }
        }
        if t % 60 == 0 {
            proben += 1;
            alle += l.verkehr.wagen.len() as u64;
            alle_fahren += l.verkehr.wagen.iter().filter(|f| f.v > 0.3).count() as u64;
            for (k, f) in l.verkehr.wagen.iter().enumerate() {
                if f.gewartet < 60 {
                    continue;
                }
                let w = l.verkehr.steht_weil(k, &l.sammlung.hindernisse);
                let i = if w.contains("vor Passant") {
                    0
                } else if w.contains("hinter einem") {
                    2
                } else if w.contains("vor Bahn") {
                    3
                } else if w.contains("darf false") {
                    1
                } else if w.contains("vor Verkehr") {
                    4
                } else {
                    5
                };
                warum[i] += 1;
            }
            for m in &l.passanten.leute {
                if !m.nah || matches!(m.tun, Tun::Drin { .. } | Tun::Heraus { .. } | Tun::Hinein { .. }) {
                    continue;
                }
                leute_nah += 1;
                let (dx, dz) = (m.ort.x - ort.x, m.ort.z - ort.z);
                leute_30 += (dx * dx + dz * dz < 900.0) as u64;
            }
        }
    }
    let takte = (n - 120) as f64;
    let je = |x: u64| x as f64 / takte;
    let p = proben.max(1) as f64;
    let stehen: u64 = warum.iter().sum();
    let anteil = |x: u64| 100.0 * x as f64 / stehen.max(1) as f64;
    let wann = if abend { "abends" } else { "morgens" };
    c.note(&format!(
        "zählen {name} {wann}, {minuten} min: Fahrzeuge bis 30/60/100 m {:.2}/{:.2}/{:.2}, davon fahrend {:.2}/{:.2}/{:.2}; verschiedene bis 60 m {}; bis 100 m Tourer/Lieferwagen/Droschke/Karren {:.2}/{:.2}/{:.2}/{:.2}; in der Stadt {:.1}, fahrend {:.0} %, je Sekunde {:.1} stehen seit 1 s und länger: vor Leuten {:.0} %, an der Kreuzung {:.0} %, hinter dem Vordermann {:.0} %, vor der Bahn {:.0} %, vor einem anderen {:.0} %, sonst {:.0} %; Leute nah {:.0}, bis 30 m {:.1}; ein Takt {:.3} ms",
        je(band[0]), je(band[1]), je(band[2]), je(faehrt[0]), je(faehrt[1]), je(faehrt[2]), gesehen.len(),
        je(sorten[0]), je(sorten[1]), je(sorten[2]), je(sorten[3]),
        alle as f64 / p, 100.0 * alle_fahren as f64 / alle.max(1) as f64, stehen as f64 / p,
        anteil(warum[0]), anteil(warum[1]), anteil(warum[2]), anteil(warum[3]), anteil(warum[4]), anteil(warum[5]),
        leute_nah as f64 / p, leute_30 as f64 / p, zeit as f64 / n as f64 / 1000.0
    ));
    Ok(())
}
