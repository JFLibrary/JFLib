// schritt -- game2 --schritt [--nur fuss,leopard,gefecht] [--landstrich [SEED]]: what a tick of the training area costs, part by part, in about a
// minute (docs/LEISTUNG_PLAN.md, J2); game2 --schritt --summe [--nur gefecht,zuschauer,platz] [--sekunden S]: the same fight's checksum second by
// second, to hold one state of the program against another: as long as the lines agree, every tick made the same.
// game2 --schritt --rast [--nur ..] [--verlauf ART]: which vehicles do not come to rest; how one of a kind moves in 48 ticks.
//
// The clocks are game2_core's (uhren.rs).  Half of the ticks run with them and half without: the times per tick come from those without, the parts
// from the others.  Beside them stands how long a fixed piece of arithmetic took all the while: on a computer that has other work it takes longer, and
// so does everything else here.  How often something was done does not depend on that.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use base::rng::Pcg32;
use game2_core::ablauf::Summe;
use game2_core::munster::Gelaende;
use game2_core::spiel::{Eingabe, Spiel};
use game2_core::uhren::{self, Uhr};

use crate::{out, Ctx};

/// the measured places: their name, what happens there, seconds before the measurement
const LAGEN: [(&str, &str, usize); 3] = [("fuss", "zu Fuß, alles steht", 8), ("leopard", "im Leopard, er fährt", 8), ("gefecht", "Gefecht, 40 s nach seinem Beginn, im Leopard", 40)];
/// ticks measured at each
const TAKTE: usize = 600;
/// the clocks run in so many ticks one after the other, then not in as many (no multiple of what the game does every so many ticks)
const WECHSEL: usize = 7;

fn ns() -> u64 {
    plat::time_us() * 1000
}

/// a fixed piece of arithmetic (us): how fast this computer is just now
fn vergleich() -> f64 {
    let t = plat::time_us();
    let mut x = 1.000_000_1f64;
    for k in 0..60_000u32 {
        x = x * 1.000_000_3 + f64::from(k & 7) * 1e-9;
    }
    core::hint::black_box(x);
    (plat::time_us() - t) as f64
}

fn rang(sortiert: &[f64], anteil: f64) -> f64 {
    sortiert.get(((sortiert.len() as f64 - 1.0) * anteil + 0.5) as usize).copied().unwrap_or(0.0)
}

fn will(name: &str) -> bool {
    crate::arg("--nur").is_none_or(|n| n.split(',').any(|x| x == name))
}

pub fn run() -> i32 {
    let g = crate::app::munster_gelaende();
    let lauf = || if crate::flag("--summe") { summen(&g) } else if crate::flag("--rast") { rasten(&g) } else { zeiten(&g) };
    match lauf() {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --schritt: {e}\n"));
            1
        }
    }
}

// ---------------------------------------------------------------- the times

fn zeiten(g: &Arc<Gelaende>) -> Result<(), String> {
    for (name, was, vorher) in LAGEN.into_iter().filter(|l| will(l.0)) {
        let mut s = crate::t_munster::spiel(g)?;
        let (faehrt, gefecht) = (name != "fuss", name == "gefecht");
        if faehrt {
            s.benutzen("panzer:0");
        }
        for k in 0..60 * vorher {
            s.tick(&Eingabe { gefecht: gefecht && k == 30, ..Eingabe::default() });
        }
        let e = Eingabe { vor: if faehrt { 1.0 } else { 0.0 }, ..Eingabe::default() };
        uhren::null();
        let (mut ohne, mut rechner) = (Vec::with_capacity(TAKTE), Vec::new());
        for k in 0..TAKTE {
            let mit = (k / WECHSEL) % 2 == 1;
            uhren::stellen(mit.then_some(ns as fn() -> u64));
            let t = plat::time_us();
            s.tick(&e);
            if !mit {
                ohne.push((plat::time_us() - t) as f64 * 1e-3);
            }
            uhren::stellen(None);
            if k % 20 == 0 {
                rechner.push(vergleich());
            }
        }
        // (those that took longest, by their number: the same ones in every run are the game's, others the computer's)
        let mut lange: Vec<(f64, usize)> = ohne.iter().copied().zip((0..TAKTE).filter(|k| (k / WECHSEL) % 2 == 0)).collect();
        lange.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let lange: Vec<String> = lange.iter().take(6).map(|(t, k)| format!("{k}: {t:.1}")).collect();
        ohne.sort_unstable_by(f64::total_cmp);
        rechner.sort_unstable_by(f64::total_cmp);
        let mut summe = Summe::default();
        if let Some(g) = &s.gefecht {
            g.summe(&s.sim, &mut summe, true);
        }
        let st = s.sim.stats();
        let (ganz, takte) = uhren::lesen(Uhr::Schritt);
        out(&format!("\n{was}: {:.2} ms je Schritt (Median), 95 % unter {:.2}, 99 % unter {:.2}, höchstens {:.2}\n", rang(&ohne, 0.5), rang(&ohne, 0.95), rang(&ohne, 0.99), rang(&ohne, 1.0)));
        out(&format!("  {} Fahrzeuge, {} Körper, davon {} wach, {} Berührungen; Vergleichsarbeit {:.0} us (schnellste {:.0}); Stand {:016x}\n", s.gefecht.as_ref().map_or(0, |g| g.panzer.len()), st.bodies, st.awake, st.manifolds, rang(&rechner, 0.5), rang(&rechner, 0.0), summe.h));
        out(&format!("  die längsten Schritte (welcher: ms): {}\n", lange.join(", ")));
        let n = takte.max(1) as f64;
        out(&format!("  {:>8} {:>6} {:>9}\n", "ms", "%", "Aufrufe"));
        for &u in Uhr::ALLE {
            let ((tief, text), (zeit, zahl)) = (u.text(), uhren::lesen(u));
            if zahl == 0 {
                continue;
            }
            if zeit > 0 {
                out(&format!("  {:>8.3} {:>6.1} {:>9.1}  {}{text}\n", zeit as f64 * 1e-6 / n, 100.0 * zeit as f64 / ganz.max(1) as f64, zahl as f64 / n, "  ".repeat(tief)));
            } else {
                out(&format!("  {:>8} {:>6} {:>9.1}  {text}\n", "", "", zahl as f64 / n));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- what does not rest

/// which vehicles feel for the ground though nothing moves them, and whether their place stays the same to the last bit
fn rasten(g: &Arc<Gelaende>) -> Result<(), String> {
    for (name, was, vorher) in LAGEN.into_iter().filter(|l| will(l.0)) {
        let mut s = crate::t_munster::spiel(g)?;
        if name != "fuss" {
            s.benutzen("panzer:0");
        }
        for k in 0..60 * vorher {
            s.tick(&Eingabe { gefecht: name == "gefecht" && k == 30, ..Eingabe::default() });
        }
        out(&format!("\n{was}\n"));
        let lagen = |s: &Spiel| s.gefecht.iter().flat_map(|g| &g.panzer).map(|p| s.sim.iso(p.koerper)).collect::<Vec<_>>();
        let takte = 120;
        let mut vor = lagen(&s);
        let n = vor.len();
        let (mut gleich, mut weit) = (alloc::vec![0u32; n], alloc::vec![0.0f64; n]);
        for _ in 0..takte {
            s.tick(&Eingabe::default());
            let nun = lagen(&s);
            for i in 0..n {
                if let (Some(a), Some(b)) = (vor[i], nun[i]) {
                    gleich[i] += u32::from(a == b);
                    weit[i] = weit[i].max((a.pos - b.pos).length());
                }
            }
            vor = nun;
        }
        // (--verlauf ART: how the first of this kind moves, tick by tick: mm and mm/s, a thousandth of a radian)
        if let Some(art) = crate::arg("--verlauf") {
            let Some(n) = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art.datei() == art)) else { return Err(format!("--verlauf {art}: das gibt es nicht")) };
            let null = lagen(&s)[n].unwrap_or(physics::Iso::IDENTITY);
            for k in 0..48 {
                s.tick(&Eingabe::default());
                let Some(p) = s.gefecht.as_ref().and_then(|g| g.panzer.get(n)) else { break };
                let (l, st) = (s.sim.iso(p.koerper).unwrap_or(null), p.stand(&s.sim));
                let (d, w, v) = ((l.pos - null.pos) * 1e3, null.rot.conjugate().mul(l.rot), s.sim.velocity(p.koerper).unwrap_or_default());
                out(&format!("  {k:>2}  weg {:7.3} {:7.3} {:7.3}  dreh {:7.3} {:7.3} {:7.3}  v {:7.1} {:7.1} {:7.1}  hub {:.4?} {:.4?}  dreht {:.3}\n", d.x, d.y, d.z, 2e3 * w.x, 2e3 * w.y, 2e3 * w.z, 1e3 * v.0.x, 1e3 * v.0.y, 1e3 * v.0.z, &st.hub[0][..p.bau.n()], &st.hub[1][..p.bau.n()], st.rotor[1]));
            }
            continue;
        }
        let Some(g) = &s.gefecht else { continue };
        for (i, p) in g.panzer.iter().enumerate() {
            let r = p.rast();
            let v = s.sim.velocity(p.koerper).unwrap_or_default();
            out(&format!("  {i:>3} {:<22} seite {} ruhig {:>4} {} gleich {:>3} weit {:.2e} v {:.1e} w {:.1e} nah {:>2} nachgesehen {}\n", p.bau.art.datei(), p.seite, r.0, if g.an && !p.bau.art.wartet() && !p.zerstoert() { "bemannt" } else { "       " }, gleich[i], weit[i], v.0.length(), v.1.length(), r.1, r.2));
        }
        out(&format!("  Punkte im Netz {}, Wege {}\n", g.strassen.netz().0.len(), g.strassen.netz().1.count()));
        // ---- a ray under a wheel: through the trees, with what is near looked up once
        let filter = physics::Filter::mask(game2_core::welt::EBENE_WELT | game2_core::welt::EBENE_TUER | game2_core::welt::EBENE_DECK);
        let w = s.sim.world();
        let orte: Vec<physics::Vec3> = g.panzer.iter().map(|p| p.lage(&s.sim).pos).collect();
        let runter = -physics::Vec3::Y;
        let mal = 40;
        let mut x = 0.0;
        let t = ns();
        for _ in 0..mal {
            for o in &orte {
                for k in 0..16 {
                    x += w.ray_cast(*o + physics::Vec3::new(k as f64 * 0.2, 0.8, 0.0), runter, 1.4, &filter).map_or(0.0, |h| h.1.t);
                }
            }
        }
        let baum = ns() - t;
        let mut nahe: Vec<physics::Nearby> = orte.iter().map(|_| physics::Nearby::new()).collect();
        let mut y = 0.0;
        let t = ns();
        for _ in 0..mal {
            for (o, q) in orte.iter().zip(&mut nahe) {
                q.look(w, &physics::Aabb::new(*o - physics::Vec3::new(0.0, 1.0, 0.0), *o + physics::Vec3::new(3.2, 1.0, 0.0)), 1.0, &filter);
                for k in 0..16 {
                    y += q.ray_cast(w, *o + physics::Vec3::new(k as f64 * 0.2, 0.8, 0.0), runter, 1.4).map_or(0.0, |h| h.1.t);
                }
            }
        }
        let zusammen = ns() - t;
        let zahl = (mal * 16 * orte.len()) as f64;
        out(&format!("  ein Strahl: {:.0} ns durch die Bäume, {:.0} ns zusammen nachgesehen ({} {})\n", baum as f64 / zahl, zusammen as f64 / zahl, x.to_bits() == y.to_bits(), w.trees().map(|t| t.len()).iter().map(|n| format!("{n}")).collect::<Vec<_>>().join("+")));
    }
    Ok(())
}

// ---------------------------------------------------------------- the checksums

/// what the player does in this tick of a run
fn haende(name: &str, k: u32) -> Eingabe {
    let e = Eingabe::default();
    match name {
        // (he drives, turns, fires, changes his seat and lays his gun)
        "gefecht" => {
            let t = k % 1200;
            let platz = match t { 1 => Some(2), 420 => Some(1), 900 => Some(0), _ => None };
            Eingabe { gefecht: k == 90, vor: if t < 400 { 1.0 } else if t > 900 { 0.6 } else { 0.0 }, seite: [0.0, 0.5, 0.0, -0.4][(k / 90 % 4) as usize], feuer: t > 420 && t.is_multiple_of(45), halten: t > 700 && t < 760, mg: t > 760 && t < 860, platz, ..e }
        }
        // (he stands and looks on)
        "zuschauer" => Eingabe { gefecht: k == 60, ..e },
        // (no fight: from one vehicle to the next, in each of them whatever the keys do: it runs into others, fires at them, opens, digs, tows)
        _ => {
            let (stelle, t) = (k / 150, k % 150);
            let mut w = Pcg32::derive(0x7363_6872, u64::from(k / 15));
            let mut halb = || if w.f64() < 0.5 { 1.0 } else { -1.0 };
            let (vor, seite) = (halb(), halb());
            let mut z = Pcg32::derive(0x7461_7374, u64::from(k));
            let mut mal = |p: f64| z.f64() < p;
            Eingabe { wechsel: i8::from(t == 1), vor, seite, bremse: mal(0.02), feuer: mal(0.04), halten: t > 100 && t < 120, mg: t > 120, platz: if mal(0.02) { Some((stelle % 4) as u8) } else { None }, auf: mal(0.012), arbeit: mal(0.012), kuppeln: mal(0.012), nebel: mal(0.006), hinlegen: mal(0.004), waffe: if mal(0.01) { Some((k % 3) as u8) } else { None }, sinken: stelle % 2 == 0 && mal(0.3), ..e }
        }
    }
}

/// a run's checksum: every tick what it can go apart in, every second everything; `melde`: the second, the sum up to there
pub fn verlauf(g: &Arc<Gelaende>, name: &str, sekunden: u32, mut melde: impl FnMut(u32, &Summe, &Spiel)) -> Result<Summe, String> {
    let mut s = crate::t_munster::spiel(g)?;
    if name != "zuschauer" {
        s.benutzen("panzer:0");
    }
    let mut summe = Summe::default();
    for k in 0..60 * sekunden {
        s.tick(&haende(name, k));
        let voll = k % 60 == 59;
        if let Some(g) = &s.gefecht {
            g.summe(&s.sim, &mut summe, voll);
        }
        summe.spiel(&s);
        if voll {
            melde(k / 60 + 1, &summe, &s);
        }
    }
    Ok(summe)
}

fn summen(g: &Arc<Gelaende>) -> Result<(), String> {
    let sekunden = crate::arg("--sekunden").and_then(|v| v.parse::<u32>().ok());
    for (name, lang) in [("gefecht", 90), ("zuschauer", 60), ("platz", 325)].into_iter().filter(|l| will(l.0)) {
        let summe = verlauf(g, name, sekunden.unwrap_or(lang), |t, x, s| {
            let (mut tot, mut schuesse) = (0, 0);
            for p in s.gefecht.iter().flat_map(|g| &g.panzer) {
                tot += u32::from(p.zerstoert());
                schuesse += p.schuss.map_or(0, |s| s.nr);
            }
            out(&format!("{name} {t:>4} s {:016x}  {tot} zerstört, {schuesse} Schüsse, {} wach\n", x.h, s.sim.stats().awake));
        })?;
        out(&format!("game2 schritt {name}={:016x} values={}\n", summe.h, summe.n));
    }
    Ok(())
}

// ---------------------------------------------------------------- the check (in the group munster)

/// the clocks change nothing and lose nothing
pub fn pruefen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let sekunden = if c.quick { 3 } else { 6 };
    let ohne = verlauf(g, "gefecht", sekunden, |_, _, _| {})?;
    uhren::null();
    uhren::stellen(Some(ns));
    let mit = verlauf(g, "gefecht", sekunden, |_, _, _| {});
    uhren::stellen(None);
    let mit = mit?;
    c.check(mit == ohne, || format!("schritt: mit den Uhren {:016x}, ohne sie {:016x}", mit.h, ohne.h));
    let (ganz, takte) = uhren::lesen(Uhr::Schritt);
    c.check(takte == u64::from(60 * sekunden), || format!("schritt: {takte} Schritte gemessen"));
    // (what lies side by side in a tick is all of it but a few hundredths; what lies in a part is no more than that part)
    let teile: u64 = Uhr::ALLE.iter().filter(|u| u.text().0 == 1).map(|u| uhren::lesen(*u).0).sum();
    c.check(teile <= ganz + ganz / 50 && teile * 10 > ganz * 9, || format!("schritt: die Teile {} von {} us", teile / 1000, ganz / 1000));
    let drin: u64 = Uhr::ALLE.iter().skip_while(|u| **u != Uhr::Vorher).skip(1).take_while(|u| u.text().0 > 1).filter(|u| u.text().0 == 2).map(|u| uhren::lesen(*u).0).sum();
    let vorher = uhren::lesen(Uhr::Vorher).0;
    c.check(drin <= vorher + vorher / 20 && drin * 10 > vorher * 8, || format!("schritt: im Gefecht {} von {} us", drin / 1000, vorher / 1000));
    // (stopped they count nothing)
    uhren::null();
    verlauf(g, "gefecht", 1, |_, _, _| {})?;
    c.check(Uhr::ALLE.iter().all(|u| uhren::lesen(*u) == (0, 0)), || String::from("schritt: angehalten zählen die Uhren weiter"));
    Ok(())
}

/// a way through the net worked out the plain way, every junction and every street looked at each time: what `Strassen::weg` has to give
fn weg_schlicht(knoten: &[[f64; 2]], kanten: &[(usize, usize, &[[f64; 2]], f64)], (ka, ja): (usize, usize), (kb, jb): (usize, usize), nach: [f64; 2], meiden: &[usize]) -> Vec<[f64; 2]> {
    let d2 = |a: [f64; 2], b: [f64; 2]| physics::math::sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]));
    let (a, b) = (kanten[ka], kanten[kb]);
    let mut aus: Vec<[f64; 2]> = Vec::new();
    if ka == kb && !meiden.contains(&ka) {
        if ja <= jb { aus.extend(&a.2[ja..=jb]) } else { aus.extend(a.2[jb..=ja].iter().rev()) }
        aus.push(nach);
        return aus;
    }
    let n = knoten.len();
    let mut kosten = alloc::vec![f64::INFINITY; n];
    let mut durch: Vec<Option<usize>> = alloc::vec![None; n];
    let mut fertig = alloc::vec![false; n];
    let teil = |p: &[[f64; 2]], a: usize, b: usize| -> f64 { p[a.min(b)..=a.max(b)].windows(2).map(|w| d2(w[0], w[1])).sum() };
    kosten[a.0] = teil(a.2, 0, ja);
    kosten[a.1] = teil(a.2, ja, a.2.len() - 1);
    while let Some(u) = (0..n).filter(|&i| !fertig[i] && kosten[i].is_finite()).fold(None, |u: Option<usize>, i| if u.is_none_or(|u| kosten[i] < kosten[u]) { Some(i) } else { u }) {
        fertig[u] = true;
        for (i, k) in kanten.iter().enumerate() {
            let w = if k.0 == u { k.1 } else if k.1 == u { k.0 } else { continue };
            let c = kosten[u] + k.3 * if meiden.contains(&i) { 6.0 } else { 1.0 } + 8.0;
            if c < kosten[w] {
                (kosten[w], durch[w]) = (c, Some(i));
            }
        }
    }
    let ziel = if kosten[b.0] + teil(b.2, 0, jb) <= kosten[b.1] + teil(b.2, jb, b.2.len() - 1) { b.0 } else { b.1 };
    let mut kette: Vec<(usize, usize)> = Vec::new();
    let mut u = ziel;
    while let Some(i) = durch[u] {
        kette.push((i, u));
        u = if kanten[i].0 == u { kanten[i].1 } else { kanten[i].0 };
        if kette.len() > n {
            break;
        }
    }
    if u == a.0 { aus.extend(a.2[0..=ja].iter().rev()) } else { aus.extend(&a.2[ja..]) }
    aus.push(knoten[u]);
    for &(i, bis) in kette.iter().rev() {
        if kanten[i].1 == bis { aus.extend(kanten[i].2) } else { aus.extend(kanten[i].2.iter().rev()) }
        aus.push(knoten[bis]);
    }
    if ziel == b.0 { aus.extend(&b.2[0..=jb]) } else { aus.extend(b.2[jb..].iter().rev()) }
    aus.push(nach);
    aus
}

/// the ways the crews ask for: the same point for point as worked out the plain way, also round streets they would rather not take
pub fn wege_pruefen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let s = crate::t_munster::spiel(g)?;
    let Some(g) = &s.gefecht else { return Err(String::from("wege: kein Gefecht")) };
    let mut w = Pcg32::derive(0x7765_6765, 1);
    for (name, netz) in [("Land", Some(&*g.strassen)), ("Wasser", g.wasserwege.as_deref())] {
        let Some(netz) = netz else { continue };
        let (knoten, kanten) = netz.netz();
        let kanten: Vec<_> = kanten.collect();
        let (mut punkte, mut umwege) = (0, 0);
        for k in 0..if c.quick { 12 } else { 40 } {
            let mut ort = || [(w.f64() - 0.5) * 1900.0, (w.f64() - 0.5) * 1900.0];
            let (von, nach) = (ort(), ort());
            // (the nearest place on the net: of equal ones the first)
            let nah = |q: [f64; 2]| {
                let mut best = (0, 0, f64::INFINITY);
                for (i, k) in kanten.iter().enumerate() {
                    for (j, p) in k.2.iter().enumerate() {
                        let d = physics::math::sqrt((p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]));
                        if d < best.2 {
                            best = (i, j, d);
                        }
                    }
                }
                best
            };
            let (a, b) = (nah(von), nah(nach));
            c.check(netz.naechste(von) == Some(a) && netz.naechste(nach) == Some(b), || format!("wege {name} {k}: der nächste Punkt {:?} statt {a:?}", netz.naechste(von)));
            let gerade = weg_schlicht(knoten, &kanten, (a.0, a.1), (b.0, b.1), nach, &[]);
            let neu = netz.weg(von, nach, &[]);
            c.check(neu == gerade, || format!("wege {name} {k}: {} Punkte statt {}, von {von:?} nach {nach:?}", neu.len(), gerade.len()));
            // (some of the streets it took it shall not take)
            let meiden: Vec<usize> = kanten.iter().enumerate().filter(|(_, k)| gerade.contains(&k.2[1])).map(|(i, _)| i).step_by(3).collect();
            let anders = weg_schlicht(knoten, &kanten, (a.0, a.1), (b.0, b.1), nach, &meiden);
            c.check(netz.weg(von, nach, &meiden) == anders, || format!("wege {name} {k}: ein anderer Umweg um {} Wege", meiden.len()));
            punkte += gerade.len();
            umwege += u32::from(anders != gerade);
        }
        c.check(punkte > 200 && umwege > 3, || format!("wege {name}: {punkte} Punkte, {umwege} Umwege"));
        out(&format!("  wege {name}: {} Punkte, {} Wege im Netz; {punkte} Punkte verglichen, {umwege} Umwege\n", knoten.len(), kanten.len()));
    }
    Ok(())
}
